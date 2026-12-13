//! A configuration session on a channel that is not unlocked (CPW, CFG, NET).

use bliti_core::channel::messages::Secret;

use super::*;
use crate::password::{Fake, Protection};

/// The proposal as a channel that is not unlocked reads it.
fn withheld() -> Map<String, Json> {
	let mut document = proposal();
	document["attachments"][0]["security"]["passphrase"] = Json::Null;
	document
}

fn protected() -> Protection {
	Protection::Protected("admin".to_owned())
}

/// A device holding a configuration with a secret in it, and a channel to it with control
/// protected and the channel not unlocked.
async fn locked() -> (Device, Lock, std::sync::Arc<Fake>) {
	let device = Device::holding(settled(proposal()), false).await;
	let (gate, fake) = Gate::fake(protected(), "right");
	(device, gate.lock(), fake)
}

/// Open a session on `lock`'s channel and take its opening `configuration` and `state`.
async fn opened_on(device: &Device, lock: &Lock) -> (Client, JoinHandle<()>, Map<String, Json>) {
	let (mut client, task) = open_on(device.configurator.clone(), lock.clone()).await;
	let Message::Configuration { document, .. } = recv(&mut client).await else {
		panic!("a session opens with the configuration");
	};
	assert!(matches!(recv(&mut client).await, Message::State { .. }));
	(client, task, document)
}

async fn unlock(lock: &Lock) {
	assert_eq!(
		lock.unlock(Secret::new("right"), &Peer::default()).await,
		Message::Unlocked
	);
}

/// The secrets go as `null` until the channel is unlocked, and then the configuration held is sent
/// again whole (NET, CFG).
#[tokio::test]
async fn secrets_are_withheld_until_the_channel_is_unlocked() {
	let (device, lock, _) = locked().await;
	let (mut client, _task, document) = opened_on(&device, &lock).await;
	assert_eq!(document, withheld());

	unlock(&lock).await;
	let (resent, _) = recv_held(&mut client).await;
	assert_eq!(resent, proposal());
}

/// A proposal is answered `locked` alone, and nothing reaches the backend or the store (CPW, CFG).
#[tokio::test]
async fn a_proposal_is_answered_locked() {
	let (device, lock, _) = locked().await;
	let (mut client, _task, _) = opened_on(&device, &lock).await;

	propose(&mut client, recorded()).await;
	assert_eq!(recv(&mut client).await, Message::Locked);
	assert!(
		quiet(&mut client).await,
		"nothing follows a locked proposal"
	);
	assert_eq!(device.log.calls(), []);
	assert_eq!(device.store().load().unwrap(), Some(settled(proposal())));
}

/// A busy session on a channel that is not unlocked is told it is locked, not busy (CFG).
#[tokio::test]
async fn locked_comes_before_busy() {
	let (device, lock, _) = locked().await;
	let (_first, _first_task, _) = device.opened().await;
	let (mut second, _second_task, _) = opened_on(&device, &lock).await;
	propose(&mut second, recorded()).await;
	assert_eq!(recv(&mut second).await, Message::Locked);
}

/// Scanning and surveying need no unlocked channel (CPW).
#[tokio::test]
async fn scanning_is_served_on_a_locked_channel() {
	let (device, lock, _) = locked().await;
	let (mut client, _task, _) = opened_on(&device, &lock).await;
	send(&mut client, Message::Scan { interface: None }).await;
	assert!(matches!(recv(&mut client).await, Message::Networks { .. }));
}

/// Once unlocked, a proposal is saved, and one writing a withheld secret back as `null` is refused
/// at that member (NET).
#[tokio::test]
async fn an_unlocked_channel_proposes_and_a_withheld_secret_is_refused() {
	let (device, lock, _) = locked().await;
	let (mut client, _task, _) = opened_on(&device, &lock).await;
	unlock(&lock).await;
	let _resent = recv_held(&mut client).await;

	propose(&mut client, withheld()).await;
	assert!(matches!(
		recv(&mut client).await,
		Message::CannotConfigure { at, .. } if at == passphrase()
	));
	let (held, _) = recv_held(&mut client).await;
	assert_eq!(held, proposal(), "nothing was saved");

	proposed(&mut client, recorded()).await;
}

/// Open control takes every proposal and withholds nothing (CPW).
#[tokio::test]
async fn open_control_withholds_nothing() {
	let (device, lock, fake) = locked().await;
	fake.set_protection(Protection::Open);
	let (mut client, _task, document) = opened_on(&device, &lock).await;
	assert_eq!(document, proposal());
	proposed(&mut client, recorded()).await;
}
