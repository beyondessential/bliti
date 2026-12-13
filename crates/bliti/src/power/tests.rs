use std::sync::atomic::{AtomicBool, Ordering};

use tokio_util::compat::TokioAsyncReadCompatExt;

use super::*;

/// What happened while going away, in the order it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
	Ended,
	Carried(Act),
}

/// A system that records what it was asked to carry out, and fails where told to.
#[derive(Default)]
struct Recording {
	steps: Arc<Mutex<Vec<Step>>>,
	fail: AtomicBool,
}

impl System for Recording {
	fn carry_out(&self, act: Act) -> anyhow::Result<()> {
		self.steps.lock().unwrap().push(Step::Carried(act));
		if self.fail.load(Ordering::SeqCst) {
			anyhow::bail!("told to fail");
		}
		Ok(())
	}
}

fn controller(acts: Vec<Act>, fail: bool) -> (Controller, Arc<Mutex<Vec<Step>>>) {
	let system = Recording::default();
	system.fail.store(fail, Ordering::SeqCst);
	let steps = system.steps.clone();
	let ended = steps.clone();
	let controller = Controller::new(
		acts,
		Arc::new(system),
		Box::new(move || {
			let ended = ended.clone();
			Box::pin(async move { ended.lock().unwrap().push(Step::Ended) })
		}),
	);
	(controller, steps)
}

/// Wait until `steps` holds `count` of them, or fail the test.
async fn until(steps: &Arc<Mutex<Vec<Step>>>, count: usize) -> Vec<Step> {
	tokio::time::timeout(Duration::from_secs(10), async {
		loop {
			let seen = steps.lock().unwrap().clone();
			if seen.len() >= count {
				return seen;
			}
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
	})
	.await
	.expect("the steps happen")
}

#[test]
fn every_act_has_one_wire_name() {
	for act in [Act::Restart, Act::Reboot, Act::PowerOff] {
		assert_eq!(Act::from_name(act.name()), Some(act));
	}
	assert_eq!(Act::from_name("hibernate"), None);
}

#[test]
fn every_cause_has_its_wire_name() {
	assert_eq!(Cause::ManualControl.name(), "manual-control");
	assert_eq!(Cause::LowBattery.name(), "low-battery");
	assert_eq!(Cause::WindowEnded.name(), "window-ended");
}

const MANUAL: fn(Act) -> Going = |act| Going {
	act: Away::Power(act),
	cause: Cause::ManualControl,
};

fn cannot(at: &str, reason: &str) -> CannotAct {
	CannotAct {
		at: at.to_owned(),
		reason: reason.to_owned(),
	}
}

const LOW_BATTERY: Going = Going {
	act: Away::Power(Act::PowerOff),
	cause: Cause::LowBattery,
};

/// An act the device did not list is refused at the `act` asked for, and so is every act once one has
/// been accepted, at the whole message (CTL).
#[tokio::test]
async fn only_the_first_listed_act_is_accepted() {
	let (controller, _) = controller(vec![Act::Reboot, Act::PowerOff], false);
	let peer = Peer::default();
	// Held open, so the act accepted waits on it rather than being carried out under the test.
	let _session = controller.session();

	assert_eq!(
		controller.ask("restart", &peer).unwrap_err(),
		cannot("$['act']", "this device cannot restart")
	);
	assert_eq!(
		controller.ask("hibernate", &peer).unwrap_err(),
		cannot("$['act']", "this device cannot hibernate")
	);
	// Held, so the act accepted stays the one the slot is taken for.
	let rebooting = controller.ask("reboot", &peer).expect("accepted");
	assert_eq!(rebooting.act(), Act::Reboot);
	assert_eq!(
		controller.ask("power-off", &peer).unwrap_err(),
		cannot("$", "the device is already rebooting")
	);
}

/// Every open feed is told before any session is ended, the connections are dropped once every
/// session has closed, and only then is the act carried out (CTL, "Going away").
#[tokio::test]
async fn going_away_tells_every_feed_then_ends_every_session_then_acts() {
	let (controller, steps) = controller(vec![Act::Reboot], false);
	let mut first = controller.feed();
	let mut second = controller.feed();
	let mut session = controller.session();

	// Carrying the acceptance out goes away, as serving the stream does.
	let accepted = controller
		.ask("reboot", &Peer::default())
		.expect("accepted");
	assert_eq!(accepted.act(), Act::Reboot);
	accepted.carry_out();

	assert_eq!(first.going().await, MANUAL(Act::Reboot));
	assert_eq!(second.going().await, MANUAL(Act::Reboot));
	let ending = tokio::time::timeout(Duration::from_millis(200), session.ending()).await;
	assert!(ending.is_err(), "no session ends until every feed is told");

	first.told();
	drop(second);
	tokio::time::timeout(Duration::from_secs(1), session.ending())
		.await
		.expect("every session ends once every feed is told");
	tokio::time::sleep(Duration::from_millis(100)).await;
	assert!(
		steps.lock().unwrap().is_empty(),
		"nothing is dropped while a session is open"
	);

	drop(session);
	assert_eq!(
		until(&steps, 2).await,
		vec![Step::Ended, Step::Carried(Act::Reboot)]
	);
}

/// A feed that opens once the device is going is told at once.
#[tokio::test]
async fn a_feed_opened_while_going_is_told_at_once() {
	let (controller, _) = controller(vec![Act::Restart], false);
	let _session = controller.session();
	controller
		.ask("restart", &Peer::default())
		.expect("accepted")
		.carry_out();
	tokio::time::sleep(Duration::from_millis(50)).await;

	let mut late = controller.feed();
	assert_eq!(
		tokio::time::timeout(Duration::from_secs(1), late.going())
			.await
			.unwrap(),
		MANUAL(Act::Restart)
	);
}

/// An act that fails is logged, and the device takes acts again rather than refusing every one for
/// the rest of its life (CTL).
#[tokio::test]
async fn a_failed_act_leaves_the_device_taking_acts_again() {
	let (controller, steps) = controller(vec![Act::PowerOff], true);
	controller
		.ask("power-off", &Peer::default())
		.expect("accepted")
		.carry_out();
	until(&steps, 2).await;
	tokio::time::sleep(Duration::from_millis(50)).await;

	let mut session = controller.session();
	let ending = tokio::time::timeout(Duration::from_millis(100), session.ending()).await;
	assert!(
		ending.is_err(),
		"a session opened after the failure is left alone"
	);
	assert_eq!(
		controller
			.ask("power-off", &Peer::default())
			.expect("accepted")
			.act(),
		Act::PowerOff
	);
}

/// A device offering nothing lists nothing, and refuses whatever it is asked.
#[tokio::test]
async fn a_controller_offering_nothing_refuses_everything() {
	let controller = Controller::none();
	assert!(controller.inner.acts.is_empty());
	assert!(controller.ask("reboot", &Peer::default()).is_err());
}

/// A low-battery shutdown is announced with its cause, runs the whole of going away, and powers off
/// (LOW, "Shutting down").
#[tokio::test]
async fn a_low_battery_shutdown_goes_away_and_powers_off() {
	let (controller, steps) = controller(vec![Act::Reboot, Act::PowerOff], false);
	let mut feed = controller.feed();
	assert_eq!(controller.low_battery(|| {}), Ok(()));
	assert_eq!(feed.going().await, LOW_BATTERY);
	feed.told();
	assert_eq!(
		until(&steps, 2).await,
		vec![Step::Ended, Step::Carried(Act::PowerOff)]
	);
}

/// Once a low-battery shutdown has begun, every act asked for is refused, saying so (CTL).
#[tokio::test]
async fn an_act_after_a_low_battery_shutdown_is_refused() {
	let (controller, _) = controller(vec![Act::Reboot, Act::PowerOff], false);
	let _session = controller.session();
	assert_eq!(controller.low_battery(|| {}), Ok(()));
	for act in ["reboot", "power-off"] {
		assert_eq!(
			controller.ask(act, &Peer::default()).unwrap_err(),
			cannot("$", "the device is already powering off for a low battery")
		);
	}
	assert_eq!(
		controller.low_battery(|| {}),
		Err(NotBegun::AlreadyGoing(LOW_BATTERY)),
		"a second shutdown is not begun"
	);
}

/// An act accepted first is the one carried out, and no low-battery shutdown is begun as well (LOW).
#[tokio::test]
async fn no_low_battery_shutdown_after_an_accepted_act() {
	let (controller, _) = controller(vec![Act::Reboot, Act::PowerOff], false);
	let _session = controller.session();
	let _rebooting = controller
		.ask("reboot", &Peer::default())
		.expect("accepted");
	let not_begun = controller.low_battery(|| {}).unwrap_err();
	assert_eq!(not_begun, NotBegun::AlreadyGoing(MANUAL(Act::Reboot)));
	assert_eq!(not_begun.to_string(), "the device is already rebooting");
}

/// A device that cannot power off says so rather than begin a shutdown, and takes acts as before.
#[tokio::test]
async fn a_device_that_cannot_power_off_begins_no_shutdown() {
	let (controller, steps) = controller(vec![Act::Reboot], false);
	let _session = controller.session();
	let not_begun = controller.low_battery(|| {}).unwrap_err();
	assert_eq!(not_begun, NotBegun::CannotPowerOff);
	assert_eq!(not_begun.to_string(), "this device cannot power off");
	let rebooting = controller
		.ask("reboot", &Peer::default())
		.expect("accepted");
	assert_eq!(rebooting.act(), Act::Reboot);
	assert!(steps.lock().unwrap().is_empty());
}

/// The shutdown can begin from a thread off the runtime, as the supply watcher's is.
#[tokio::test]
async fn a_low_battery_shutdown_begins_from_a_plain_thread() {
	let (controller, steps) = controller(vec![Act::PowerOff], false);
	let begun = {
		let controller = controller.clone();
		std::thread::spawn(move || controller.low_battery(|| {}))
			.join()
			.unwrap()
	};
	assert_eq!(begun, Ok(()));
	assert_eq!(
		until(&steps, 2).await,
		vec![Step::Ended, Step::Carried(Act::PowerOff)]
	);
}

/// What the run taught is recorded once the shutdown is certain and before any feed is told of it,
/// and not at all for a shutdown not begun (CHG, LOW).
#[tokio::test]
async fn the_run_is_recorded_before_going_away_and_only_when_begun() {
	let (begins, _) = controller(vec![Act::Reboot, Act::PowerOff], false);
	let _session = begins.session();
	let mut told_first = None;
	let begun = begins.low_battery(|| told_first = Some(begins.inner.going.borrow().is_some()));
	assert_eq!(begun, Ok(()));
	assert_eq!(told_first, Some(false));

	let (cannot, _) = controller(vec![Act::Reboot], false);
	let mut ran = false;
	assert_eq!(
		cannot.low_battery(|| ran = true),
		Err(NotBegun::CannotPowerOff)
	);
	assert!(!ran);

	let (already, _) = controller(vec![Act::Reboot, Act::PowerOff], false);
	let _session = already.session();
	let _rebooting = already.ask("reboot", &Peer::default()).expect("accepted");
	assert!(already.low_battery(|| ran = true).is_err());
	assert!(!ran);
}

const BLUETOOTH_OFF: Going = Going {
	act: Away::BluetoothOff,
	cause: Cause::ManualControl,
};

/// Turning Bluetooth off goes away as an act does, carries no act out, and leaves the device taking
/// acts and sessions again once every connection has ended (BTC, "Ending every connection").
#[tokio::test]
async fn bluetooth_off_goes_away_then_lets_the_slot_go() {
	let (controller, steps) = controller(vec![Act::Reboot], false);
	let mut feed = controller.feed();
	let mut session = controller.session();
	controller.take(BLUETOOTH_OFF).unwrap();
	controller.go(BLUETOOTH_OFF);

	assert_eq!(feed.going().await, BLUETOOTH_OFF);
	assert_eq!(BLUETOOTH_OFF.act.name(), "bluetooth-off");
	feed.told();
	tokio::time::timeout(Duration::from_secs(1), session.ending())
		.await
		.expect("every session ends once every feed is told");
	drop(session);
	assert_eq!(until(&steps, 1).await, vec![Step::Ended]);
	tokio::time::sleep(Duration::from_millis(50)).await;
	assert_eq!(steps.lock().unwrap().len(), 1, "nothing is carried out");

	assert_eq!(controller.busy(), None);
	let mut later = controller.session();
	let ending = tokio::time::timeout(Duration::from_millis(100), later.ending()).await;
	assert!(ending.is_err(), "a session opened afterwards is left alone");
	assert_eq!(
		controller
			.ask("reboot", &Peer::default())
			.expect("accepted")
			.act(),
		Act::Reboot
	);
}

/// A power act asked for while Bluetooth is being turned off is refused at the whole message, and a
/// Bluetooth act cannot take the slot while a power act holds it (CTL, BTC).
#[tokio::test]
async fn power_and_bluetooth_acts_refuse_each_other() {
	let (turning_off, _) = controller(vec![Act::Reboot], false);
	let _session = turning_off.session();
	turning_off.take(BLUETOOTH_OFF).unwrap();
	assert_eq!(
		turning_off.ask("reboot", &Peer::default()).unwrap_err(),
		cannot("$", "the device is already turning Bluetooth off")
	);

	let (rebooting, _) = controller(vec![Act::Reboot], false);
	let _session = rebooting.session();
	let _accepted = rebooting.ask("reboot", &Peer::default()).expect("accepted");
	assert_eq!(rebooting.take(BLUETOOTH_OFF), Err(MANUAL(Act::Reboot)));
}

/// A stream whose writes fail once the link is broken, so an acceptance cannot be delivered.
struct Broken<S> {
	inner: S,
	broken: Arc<AtomicBool>,
}

impl<S: AsyncRead + Unpin> AsyncRead for Broken<S> {
	fn poll_read(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &mut [u8],
	) -> std::task::Poll<std::io::Result<usize>> {
		std::pin::Pin::new(&mut self.inner).poll_read(cx, buf)
	}
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Broken<S> {
	fn poll_write(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &[u8],
	) -> std::task::Poll<std::io::Result<usize>> {
		if self.broken.load(Ordering::SeqCst) {
			return std::task::Poll::Ready(Err(std::io::Error::other("the link is gone")));
		}
		std::pin::Pin::new(&mut self.inner).poll_write(cx, buf)
	}

	fn poll_flush(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<std::io::Result<()>> {
		std::pin::Pin::new(&mut self.inner).poll_flush(cx)
	}

	fn poll_close(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<std::io::Result<()>> {
		std::pin::Pin::new(&mut self.inner).poll_close(cx)
	}
}

/// An act whose acceptance cannot be written is carried out all the same, and the going-away slot
/// it took is let go rather than stranded, so the device still takes acts (CTL, "Going away").
#[tokio::test]
async fn an_act_whose_answer_is_not_delivered_is_still_carried_out() {
	// The act fails, so the device is left taking acts again and the slot can be seen let go.
	let (controller, steps) = controller(vec![Act::Reboot], true);
	let broken = Arc::new(AtomicBool::new(false));
	let (client, device) = tokio::io::duplex(1 << 14);
	let serving = {
		let controller = controller.clone();
		let mut device = Broken {
			inner: device.compat(),
			broken: broken.clone(),
		};
		tokio::spawn(async move { serve(&mut device, &controller, &Peer::default()).await })
	};
	let mut client = client.compat();
	let listed = read_message(&mut client)
		.await
		.unwrap()
		.expect("the acts the device lists");
	assert!(matches!(
		read::<Message>(&listed),
		Ok(Reading::Message(Message::Acts { .. }))
	));

	broken.store(true, Ordering::SeqCst);
	let ask = Message::Act {
		act: "reboot".to_owned(),
	};
	write_message(&mut client, &ask.to_json()).await.unwrap();
	assert!(
		tokio::time::timeout(Duration::from_secs(2), serving)
			.await
			.expect("the stream ends")
			.unwrap()
			.is_err(),
		"the broken write ends the stream"
	);

	// The act could not be carried out, so the slot is let go and a later act is accepted.
	tokio::time::timeout(Duration::from_secs(5), async {
		while controller.busy().is_some() {
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
	})
	.await
	.expect("the going-away slot is let go");
	assert_eq!(
		controller
			.ask("reboot", &Peer::default())
			.expect("accepted")
			.act(),
		Act::Reboot
	);
	assert_eq!(
		steps.lock().unwrap().clone(),
		vec![Step::Ended, Step::Carried(Act::Reboot)],
		"the act is carried out even though the answer never reached the client"
	);
}

/// A stream whose writes never complete once the peer stops reading, as a bounded queue and a
/// flow-controlled link do.
struct Stalled<S> {
	inner: S,
	stalled: Arc<AtomicBool>,
}

impl<S: futures::AsyncRead + Unpin> futures::AsyncRead for Stalled<S> {
	fn poll_read(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &mut [u8],
	) -> std::task::Poll<std::io::Result<usize>> {
		std::pin::Pin::new(&mut self.inner).poll_read(cx, buf)
	}
}

impl<S: futures::AsyncWrite + Unpin> futures::AsyncWrite for Stalled<S> {
	fn poll_write(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &[u8],
	) -> std::task::Poll<std::io::Result<usize>> {
		if self.stalled.load(Ordering::SeqCst) {
			return std::task::Poll::Pending;
		}
		std::pin::Pin::new(&mut self.inner).poll_write(cx, buf)
	}

	fn poll_flush(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<std::io::Result<()>> {
		if self.stalled.load(Ordering::SeqCst) {
			return std::task::Poll::Pending;
		}
		std::pin::Pin::new(&mut self.inner).poll_flush(cx)
	}

	fn poll_close(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<std::io::Result<()>> {
		std::pin::Pin::new(&mut self.inner).poll_close(cx)
	}
}

/// An act accepted is carried out though the stream task is dropped while the acceptance is still
/// being written, so a client that goes away mid-answer never loses the act it was promised (CTL,
/// "Going away").
#[tokio::test]
async fn an_act_whose_stream_is_cancelled_mid_answer_is_still_carried_out() {
	let (controller, steps) = controller(vec![Act::Reboot], false);
	let stalled = Arc::new(AtomicBool::new(false));
	let (client, device) = tokio::io::duplex(1 << 14);
	let serving = {
		let controller = controller.clone();
		let mut device = Stalled {
			inner: device.compat(),
			stalled: stalled.clone(),
		};
		tokio::spawn(async move { serve(&mut device, &controller, &Peer::default()).await })
	};
	let mut client = client.compat();
	let listed = read_message(&mut client)
		.await
		.unwrap()
		.expect("the acts the device lists");
	assert!(matches!(
		read::<Message>(&listed),
		Ok(Reading::Message(Message::Acts { .. }))
	));

	// The peer asks, and then never reads another byte.
	stalled.store(true, Ordering::SeqCst);
	let ask = Message::Act {
		act: "reboot".to_owned(),
	};
	write_message(&mut client, &ask.to_json()).await.unwrap();
	tokio::time::sleep(Duration::from_millis(100)).await;

	// The client disconnects, dropping the whole of the future serving it.
	serving.abort();
	assert_eq!(
		until(&steps, 2).await,
		vec![Step::Ended, Step::Carried(Act::Reboot)],
		"the act is carried out though the stream was cancelled mid-answer"
	);
}
