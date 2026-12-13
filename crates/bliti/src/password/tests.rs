use futures::AsyncWriteExt;
use tokio_util::compat::TokioAsyncReadCompatExt;

use super::{account::*, *};

fn protected() -> Protection {
	Protection::Protected("admin".to_owned())
}

const PASSWD: &str = "\
root:x:0:0:root:/root:/bin/bash
daemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin
nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin
second:x:1001:1001::/home/second:/bin/bash
admin:x:1000:1000::/home/admin:/bin/bash
";

#[test]
fn login_defs_sets_the_range_and_defaults_where_it_does_not() {
	assert_eq!(login_range(""), (1000, 60000));
	assert_eq!(
		login_range("# UID_MIN 5\nUID_MIN\t\t 500\nUID_MAX 999\n"),
		(500, 999)
	);
}

/// With no account named, the control account is the regular account with the lowest user ID; one
/// named is used whatever its ID (CPW, "The control account").
#[test]
fn the_control_account_is_named_or_the_first_regular_one() {
	let accounts = parse_passwd(PASSWD);
	let first = control_account(&accounts, None, (1000, 60000)).unwrap();
	assert_eq!(first.name, "admin");
	let named = control_account(&accounts, Some("root"), (1000, 60000)).unwrap();
	assert_eq!(named.name, "root");
	assert_eq!(
		control_account(&accounts, Some("ghost"), (1000, 60000)),
		None
	);
	assert_eq!(control_account(&accounts, None, (2000, 3000)), None);
}

fn shadow(line: &str) -> Shadow {
	parse_shadow(line).remove(0)
}

fn admin() -> Account {
	parse_passwd(PASSWD)
		.into_iter()
		.find(|account| account.name == "admin")
		.unwrap()
}

/// A usable password protects control; none, an empty one, a locked account and an expired or
/// disabled one leave it open; a password kept in a shadow entry that is missing has failed (CPW).
#[test]
fn protection_follows_the_accounts_password() {
	let today = 20_000;
	let cases = [
		("admin:$6$salt$hash:19000:0:99999:7:::", protected()),
		("admin::19000:0:99999:7:::", Protection::Open),
		("admin:!:19000:0:99999:7:::", Protection::Open),
		("admin:*:19000:0:99999:7:::", Protection::Open),
		("admin:!$6$salt$hash:19000:0:99999:7:::", Protection::Open),
		// Expired yesterday, and expiring tomorrow.
		(
			"admin:$6$salt$hash:19000:0:99999:7::19999:",
			Protection::Open,
		),
		("admin:$6$salt$hash:19000:0:99999:7::20001:", protected()),
		// The password expired 100 days ago and the account went inactive 10 days after that.
		("admin:$6$salt$hash:19800:0:100:7:10::", Protection::Open),
		("admin:$6$salt$hash:19800:0:100:7:::", protected()),
		// Must change at next login is not disabled.
		("admin:$6$salt$hash:0:0:100:7:10::", protected()),
	];
	for (line, expected) in cases {
		assert_eq!(
			protection_of(&admin(), Some(&shadow(line)), today),
			expected,
			"{line}"
		);
	}

	assert!(matches!(
		protection_of(&admin(), None, today),
		Protection::Failed(_)
	));
	let inline = Account {
		password: String::new(),
		..admin()
	};
	assert_eq!(protection_of(&inline, None, today), Protection::Open);
}

#[test]
fn the_fact_reports_the_decision() {
	let (gate, fake) = Gate::fake(protected(), "pw");
	assert_eq!(gate.fact(1).value, Some("password".into()));
	fake.set_protection(Protection::Open);
	assert_eq!(gate.fact(1).value, Some("open".into()));
	fake.set_protection(Protection::Failed("shadow unreadable".to_owned()));
	let broken = gate.fact(1);
	assert_eq!(broken.value, None);
	assert_eq!(broken.status(), Some("broken"));
	assert_eq!(broken.reason(), Some("shadow unreadable"));
}

/// Open unlocks every channel, failed none, and protected only one the password was accepted on,
/// which stays unlocked whatever the account does after (CPW).
#[tokio::test]
async fn a_channel_is_unlocked_by_the_password_and_stays_unlocked() {
	let (gate, fake) = Gate::fake(protected(), "right");
	let lock = gate.lock();
	let peer = Peer::default();
	assert!(!lock.unlocked());

	assert_eq!(
		lock.unlock(Secret::new("wrong"), &peer).await,
		Message::CannotAct {
			act: "unlock".to_owned(),
			at: "$['password']".to_owned(),
			reason: "the password is wrong".to_owned(),
		}
	);
	assert!(!lock.unlocked());
	assert_eq!(
		lock.unlock(Secret::new("right"), &peer).await,
		Message::Unlocked
	);
	assert!(lock.unlocked());

	fake.set_password("changed");
	assert!(lock.unlocked());
	assert!(!gate.lock().unlocked());

	fake.set_protection(Protection::Failed("broken".to_owned()));
	assert!(!lock.unlocked());
	fake.set_protection(protected());
	assert!(lock.unlocked());
}

/// An `unlocked` sent while control was open does not hold once control is protected (CPW).
#[tokio::test]
async fn unlocking_while_open_does_not_outlast_protection() {
	let (gate, fake) = Gate::fake(Protection::Open, "right");
	let lock = gate.lock();
	assert!(lock.unlocked());
	assert_eq!(
		lock.unlock(Secret::new("anything"), &Peer::default()).await,
		Message::Unlocked
	);
	fake.set_protection(protected());
	assert!(!lock.unlocked());
}

/// Failed control refuses every password, the right one included (CPW).
#[tokio::test]
async fn failed_control_refuses_the_right_password() {
	let (gate, _) = Gate::fake(Protection::Failed("no shadow".to_owned()), "right");
	let lock = gate.lock();
	let answer = lock.unlock(Secret::new("right"), &Peer::default()).await;
	assert!(
		matches!(answer, Message::CannotAct { act, at, reason } if act == "unlock" && at == "$" && reason.contains("no shadow"))
	);
	assert!(!lock.unlocked());
}

async fn answer(stream: &mut (impl AsyncRead + Unpin)) -> Message {
	let raw = read_message(stream).await.unwrap().unwrap();
	match read::<Message>(&raw).unwrap() {
		Reading::Message(message) => message,
		other => panic!("not a message: {other:?}"),
	}
}

/// The stream answers each `unlock` exactly once, and takes another after `cannot-act` (CPW).
#[tokio::test]
async fn the_unlock_stream_answers_each_attempt() {
	let (gate, _) = Gate::fake(protected(), "right");
	let lock = gate.lock();
	let (client, device) = tokio::io::duplex(4096);
	let (mut client, mut device) = (client.compat(), device.compat());
	let served = {
		let lock = lock.clone();
		tokio::spawn(async move {
			serve(&mut device, &lock, &Peer::default(), Secret::new("wrong")).await
		})
	};

	assert!(matches!(
		answer(&mut client).await,
		Message::CannotAct { .. }
	));
	write_message(
		&mut client,
		&Message::Unlock {
			password: Secret::new("right"),
		}
		.to_json(),
	)
	.await
	.unwrap();
	assert_eq!(answer(&mut client).await, Message::Unlocked);
	assert!(lock.unlocked());

	client.close().await.unwrap();
	served.await.unwrap().unwrap();
}
