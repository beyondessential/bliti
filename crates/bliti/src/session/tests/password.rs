//! The control password over the channel: what waits on an unlocked channel, and the stream that
//! unlocks it (CPW).

use bliti_core::channel::messages::Secret;

use super::*;
use crate::password::Protection;

fn protected() -> Gate {
	Gate::fake(Protection::Protected("admin".to_owned()), "right").0
}

/// A client of a device whose control is protected, and whose power stream offers a reboot.
async fn locked(keys: &DeviceKeys, gate: Gate, system: Arc<Recorded>) -> Streams {
	let controller = Controller::new(
		vec![crate::power::Act::Reboot],
		system,
		Box::new(|| Box::pin(async {})),
	);
	paired_behind(keys, controller, Supply::default(), Case::none(), gate).await
}

/// Open a stream with `first`.
async fn opened(streams: &mut Streams, first: Message) -> Stream {
	let mut stream = streams.open().await.unwrap();
	write_message(&mut stream, &first.to_json()).await.unwrap();
	stream
}

/// Send `message` on `stream` and read what answers it.
async fn ask(stream: &mut Stream, message: Message) -> Message {
	write_message(stream, &message.to_json()).await.unwrap();
	next(stream).await
}

fn act(act: &str) -> Message {
	Message::Act {
		act: act.to_owned(),
	}
}

fn unlock(password: &str) -> Message {
	Message::Unlock {
		password: Secret::new(password),
	}
}

/// An act on a channel that is not unlocked is answered `locked`. An unlock stream unlocks the whole
/// channel, after a wrong password and a right one, so the power stream already open is then
/// answered as ever, and another channel stays locked (CPW, CTL).
#[tokio::test]
async fn an_unlock_stream_unlocks_the_channel_for_its_other_streams() {
	let gate = protected();
	let keys = keys(0x42);
	let system = Arc::new(Recorded::default());
	let mut unlocking = locked(&keys, gate.clone(), system.clone()).await;
	let mut other = locked(&keys, gate, system).await;

	let mut power = opened(&mut unlocking, Message::Power).await;
	assert!(matches!(next(&mut power).await, Message::Acts { .. }));
	assert_eq!(ask(&mut power, act("reboot")).await, Message::Locked);

	let mut unlocking_stream = opened(&mut unlocking, unlock("wrong")).await;
	assert!(matches!(
		next(&mut unlocking_stream).await,
		Message::CannotAct { act, at, .. } if act == "unlock" && at == "$['password']"
	));
	assert_eq!(
		ask(&mut unlocking_stream, unlock("right")).await,
		Message::Unlocked
	);

	let mut elsewhere = opened(&mut other, Message::Power).await;
	assert!(matches!(next(&mut elsewhere).await, Message::Acts { .. }));
	assert_eq!(ask(&mut elsewhere, act("reboot")).await, Message::Locked);
	assert_eq!(ask(&mut power, act("reboot")).await, Message::Accepted);
}

/// Tamanu's acts, Tailscale's changes and the curve's load and reset wait on an unlocked channel;
/// Tailscale's network check does not (CPW).
#[tokio::test]
async fn every_change_waits_and_a_test_does_not() {
	let mut streams = locked(&keys(0x42), protected(), Arc::new(Recorded::default())).await;

	let mut tamanu = opened(&mut streams, Message::Tamanu).await;
	assert!(matches!(
		next(&mut tamanu).await,
		Message::TamanuActs { .. }
	));
	let start = Message::TamanuAct {
		act: "start".to_owned(),
	};
	assert_eq!(ask(&mut tamanu, start).await, Message::Locked);

	let mut tailscale = opened(&mut streams, Message::Tailscale).await;
	assert!(matches!(
		next(&mut tailscale).await,
		Message::TailscaleActs { .. }
	));
	let tailscale_act = |act: &str| Message::TailscaleAct {
		act: act.to_owned(),
		method: None,
		key: None,
		name: None,
		peer: None,
	};
	for change in ["sign-in", "turn-on", "turn-off", "log-out"] {
		assert_eq!(
			ask(&mut tailscale, tailscale_act(change)).await,
			Message::Locked,
			"{change}"
		);
	}
	assert_ne!(
		ask(&mut tailscale, tailscale_act("netcheck")).await,
		Message::Locked
	);

	let mut curve = opened(&mut streams, Message::Curve).await;
	assert!(matches!(next(&mut curve).await, Message::Curves { .. }));
	let load = Message::Load {
		document: serde_json::json!({}),
	};
	assert_eq!(ask(&mut curve, load).await, Message::Locked);
	assert_eq!(ask(&mut curve, Message::Reset).await, Message::Locked);
}

/// The feed reports whether control is protected (NFO, CPW).
#[tokio::test]
async fn the_feed_reports_control_protection() {
	let mut streams = locked(&keys(0x42), protected(), Arc::new(Recorded::default())).await;
	let mut messages = Vec::new();
	// The hello and the feed, in whichever order they open.
	for _ in 0..2 {
		let mut stream = streams.accept().await.unwrap();
		messages.extend(drain(&mut stream).await);
	}
	assert!(messages.iter().any(|message| matches!(
		message,
		Message::Fact(fact) if fact.name == "control-protection"
			&& fact.value == Some("password".into())
	)));
}
