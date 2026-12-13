use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use bliti_core::channel::envelope::read;
use futures::FutureExt;
use tokio_util::compat::TokioAsyncReadCompatExt;

use super::*;
use crate::power::{Act as PowerAct, System};

/// The boot every test's window is kept in.
const BOOT: &str = "this-boot";

/// A clock that stands still until moved.
fn clock(start: u64) -> (Clock, Arc<AtomicU64>) {
	let (clock, now, _) = breakable(start);
	(clock, now)
}

/// A clock that stands still until moved, and that can be made unreadable.
fn breakable(start: u64) -> (Clock, Arc<AtomicU64>, Arc<AtomicBool>) {
	let now = Arc::new(AtomicU64::new(start));
	let broken = Arc::new(AtomicBool::new(false));
	let (reading, failing) = (now.clone(), broken.clone());
	(
		Arc::new(move || (!failing.load(Ordering::SeqCst)).then(|| reading.load(Ordering::SeqCst))),
		now,
		broken,
	)
}

struct Nothing;

impl System for Nothing {
	fn carry_out(&self, _: PowerAct) -> anyhow::Result<()> {
		Ok(())
	}
}

fn controller() -> Controller {
	Controller::new(
		vec![PowerAct::Reboot],
		Arc::new(Nothing),
		Box::new(|| Box::pin(async {})),
	)
}

struct Rig {
	_directory: tempfile::TempDir,
	setting: Setting,
	window: Window,
	controller: Controller,
	now: Arc<AtomicU64>,
	clock: Clock,
}

impl Rig {
	fn new() -> Self {
		let directory = tempfile::tempdir().unwrap();
		let setting = Setting::new(directory.path().join("lib/bluetooth.json"));
		let window = Window::new(directory.path().join("lib/window.json"), BOOT);
		let (clock, now) = clock(1_000_000);
		Self {
			_directory: directory,
			setting,
			window,
			controller: controller(),
			now,
			clock,
		}
	}

	fn load(&self) -> Bluetooth {
		Bluetooth::load(
			self.setting.clone(),
			self.window.clone(),
			self.controller.clone(),
			self.clock.clone(),
		)
	}

	fn advance(&self, by: Duration) {
		self.now.fetch_add(by.as_millis() as u64, Ordering::SeqCst);
	}
}

const MINUTE: Duration = Duration::from_secs(60);

fn off(window: Option<u64>) -> State {
	State { on: false, window }
}

/// A setting that cannot be read holds Bluetooth off, so a device taken off the air is not put
/// back on it by an unreadable file (BTC, "On and off").
#[tokio::test]
async fn a_setting_that_cannot_be_read_holds_bluetooth_off() {
	let directory = tempfile::tempdir().unwrap();
	// A directory where the file should be cannot be read as one.
	std::fs::create_dir_all(directory.path().join("bluetooth.json")).unwrap();
	let (clock, _) = clock(0);
	let bluetooth = Bluetooth::load(
		Setting::new(directory.path().join("bluetooth.json")),
		Window::new(directory.path().join("window.json"), BOOT),
		controller(),
		clock.clone(),
	);
	assert_eq!(bluetooth.state(), off(None));
	assert!(!bluetooth.state().on_air());

	// So is one that no longer parses.
	let directory = tempfile::tempdir().unwrap();
	std::fs::write(directory.path().join("bluetooth.json"), b"{\"on\": tr").unwrap();
	let bluetooth = Bluetooth::load(
		Setting::new(directory.path().join("bluetooth.json")),
		Window::new(directory.path().join("window.json"), BOOT),
		controller(),
		clock.clone(),
	);
	assert_eq!(bluetooth.state(), off(None));
}

/// A device whose Bluetooth has never been turned off holds it on (BTC, "On and off").
#[tokio::test]
async fn bluetooth_is_on_until_turned_off() {
	let rig = Rig::new();
	let bluetooth = rig.load();
	assert_eq!(
		bluetooth.state(),
		State {
			on: true,
			window: None
		}
	);
	assert_eq!(bluetooth.state().acts(), vec![Act::TurnOff]);
}

/// Turning off is kept across a restart, and takes the slot a power act would (BTC, "On and
/// off").
#[tokio::test]
async fn turning_off_is_kept() {
	let rig = Rig::new();
	let _session = rig.controller.session();
	let bluetooth = rig.load();
	let accepted = bluetooth
		.ask("turn-off", &Peer::default())
		.expect("accepted");
	assert_eq!(accepted.act(), Act::TurnOff);
	assert_eq!(bluetooth.state(), off(None));
	assert_eq!(rig.load().state(), off(None));
	assert_eq!(rig.controller.busy(), Some(TURNED_OFF));
}

/// Turning off during a window ends the window (BTC, "Turning off").
#[tokio::test]
async fn turning_off_during_a_window_ends_it() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let _session = rig.controller.session();
	let bluetooth = rig.load();
	bluetooth.press();
	let accepted = bluetooth
		.ask("turn-off", &Peer::default())
		.expect("accepted");
	assert_eq!(accepted.act(), Act::TurnOff);
	assert_eq!(bluetooth.state(), off(None));
	assert_eq!(rig.window.opened().unwrap(), None);
}

/// A press while on is ignored; one while off opens a window that a later press restarts, and the
/// window is kept across a restart of bliti (BTC, "The window").
#[tokio::test]
async fn a_press_opens_and_restarts_a_window_only_while_off() {
	let rig = Rig::new();
	rig.setting.set_on(true).unwrap();
	let bluetooth = rig.load();
	bluetooth.press();
	assert_eq!(bluetooth.state().window, None);

	rig.setting.set_on(false).unwrap();
	let bluetooth = rig.load();
	assert!(!bluetooth.state().on_air());
	bluetooth.press();
	let opened = rig.now.load(Ordering::SeqCst);
	assert_eq!(bluetooth.state(), off(Some(opened)));
	assert_eq!(bluetooth.state().acts(), vec![Act::TurnOff, Act::TurnOn]);

	rig.advance(3 * MINUTE);
	bluetooth.press();
	let restarted = rig.now.load(Ordering::SeqCst);
	assert_eq!(bluetooth.state(), off(Some(restarted)));
	assert_eq!(
		rig.load().state(),
		off(Some(restarted)),
		"kept across a restart"
	);

	rig.advance(WINDOW);
	assert_eq!(
		rig.load().state(),
		off(None),
		"a window run out while stopped is let go"
	);
	assert_eq!(rig.window.opened().unwrap(), None);
}

/// A clock that cannot be read opens no window, holds none open, and ends the one open, so a
/// window is never left to run for ever (BTC, "The window").
#[tokio::test]
async fn a_clock_that_cannot_be_read_holds_no_window_open() {
	let directory = tempfile::tempdir().unwrap();
	let setting = Setting::new(directory.path().join("lib/bluetooth.json"));
	let kept = Window::new(directory.path().join("lib/window.json"), BOOT);
	setting.set_on(false).unwrap();
	let (clock, _now, broken) = breakable(1_000_000);
	let load = || Bluetooth::load(setting.clone(), kept.clone(), controller(), clock.clone());

	let bluetooth = load();
	broken.store(true, Ordering::SeqCst);
	bluetooth.press();
	assert_eq!(bluetooth.state().window, None, "no window is opened");

	// A window opened while the clock could be read ends as soon as it cannot.
	broken.store(false, Ordering::SeqCst);
	bluetooth.press();
	let opened = bluetooth.state().window.expect("a window is open");
	broken.store(true, Ordering::SeqCst);
	bluetooth.end_window(opened);
	assert_eq!(bluetooth.state(), off(None), "the window ends");

	// And a kept window is not held open by a clock that cannot be read.
	broken.store(false, Ordering::SeqCst);
	let bluetooth = load();
	bluetooth.press();
	let opened = bluetooth.state().window.expect("a window is open");
	broken.store(true, Ordering::SeqCst);
	assert_eq!(load().state(), off(None), "no window is held open");
	assert_eq!(
		kept.opened().unwrap(),
		Some(opened),
		"and what is kept is left to be judged once the clock reads again"
	);
}

/// A window that runs out ends every connection with cause `window-ended`, and takes the device off
/// the air (BTC, "The window").
#[tokio::test(start_paused = true)]
async fn a_window_that_runs_out_goes_away() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	// The window's timer sleeps on the runtime's clock, so the device's clock follows it here.
	let start = tokio::time::Instant::now();
	let clock: Clock = Arc::new(move || Some(start.elapsed().as_millis() as u64));
	let bluetooth = Bluetooth::load(
		rig.setting.clone(),
		rig.window.clone(),
		rig.controller.clone(),
		clock,
	);
	let mut feed = rig.controller.feed();
	tokio::spawn(bluetooth.clone().keep_window());
	bluetooth.press();

	tokio::time::sleep(WINDOW - MINUTE).await;
	assert!(bluetooth.state().on_air());
	assert_eq!(feed.going().now_or_never(), None);

	// Looked at before going away gives up waiting on this feed and lets the slot go.
	tokio::time::sleep(MINUTE + Duration::from_millis(500)).await;
	assert_eq!(bluetooth.state(), off(None));
	assert_eq!(feed.going().now_or_never(), Some(WINDOW_ENDED));
}

/// A window is not ended early, nor one a later press has replaced.
#[tokio::test]
async fn only_a_window_whose_time_is_up_ends() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let bluetooth = rig.load();
	bluetooth.press();
	let first = bluetooth.state().window.unwrap();
	rig.advance(WINDOW - MINUTE);
	bluetooth.end_window(first);
	assert_eq!(bluetooth.state().window, Some(first));

	bluetooth.press();
	rig.advance(2 * MINUTE);
	bluetooth.end_window(first);
	assert!(bluetooth.state().window.is_some());
}

/// Acts not listed are refused at the selector, and turning on during a window ends the window and
/// holds Bluetooth on (BTC, "The exchange", "Turning on").
#[tokio::test]
async fn acts_are_refused_unless_listed() {
	let rig = Rig::new();
	let bluetooth = rig.load();
	let refused = bluetooth.ask("turn-on", &Peer::default()).unwrap_err();
	assert_eq!(refused.at, "$['act']");
	assert_eq!(
		bluetooth.ask("hibernate", &Peer::default()).unwrap_err().at,
		"$['act']"
	);

	rig.setting.set_on(false).unwrap();
	let bluetooth = rig.load();
	assert_eq!(
		bluetooth.ask("turn-off", &Peer::default()).unwrap_err().at,
		"$['act']"
	);
	bluetooth.press();
	assert_eq!(
		bluetooth
			.ask("turn-on", &Peer::default())
			.expect("accepted")
			.act(),
		Act::TurnOn
	);
	assert_eq!(
		bluetooth.state(),
		State {
			on: true,
			window: None
		}
	);
	assert_eq!(rig.window.opened().unwrap(), None);
	assert!(rig.load().state().on);
}

/// A Bluetooth act asked for while a power act is under way is refused at the whole message (BTC).
#[tokio::test]
async fn a_power_act_under_way_refuses_bluetooth_acts() {
	let rig = Rig::new();
	let _session = rig.controller.session();
	let bluetooth = rig.load();
	let _rebooting = rig
		.controller
		.hold(Going {
			act: Away::Power(PowerAct::Reboot),
			cause: Cause::ManualControl,
		})
		.unwrap();
	let refused = bluetooth.ask("turn-off", &Peer::default()).unwrap_err();
	assert_eq!(refused.at, "$");
	assert_eq!(refused.reason, "the device is already rebooting");
	assert!(bluetooth.state().on, "nothing changed");
}

/// A change the device cannot keep is refused at the whole message and not made, saying nothing of
/// why the device could not keep it (BTC).
#[tokio::test]
async fn a_change_that_cannot_be_kept_is_refused() {
	let directory = tempfile::tempdir().unwrap();
	// A directory where the file should be cannot be read as a setting, which holds Bluetooth off,
	// nor replaced by one, which is what no change can be kept.
	std::fs::create_dir(directory.path().join("bluetooth.json")).unwrap();
	let (clock, _) = clock(0);
	let controller = controller();
	let bluetooth = Bluetooth::load(
		Setting::new(directory.path().join("bluetooth.json")),
		Window::new(directory.path().join("window.json"), BOOT),
		controller.clone(),
		clock,
	);
	bluetooth.press();
	let open = off(bluetooth.state().window);
	assert!(open.window.is_some(), "a window is open");

	for act in ["turn-on", "turn-off"] {
		let refused = bluetooth.ask(act, &Peer::default()).unwrap_err();
		assert_eq!(refused.at, "$");
		assert_eq!(
			refused.reason, "the device could not keep the change",
			"nothing of the device's filesystem reaches the peer"
		);
		assert_eq!(bluetooth.state(), open, "nothing changed");
		assert_eq!(controller.busy(), None, "the slot is let go");
	}
}

/// Only the daemon reads what is kept: whether a device is off the air, and whether a window is
/// open, are not for an unprivileged local process to see.
#[cfg(unix)]
#[tokio::test]
async fn only_the_daemon_can_read_what_is_kept() {
	use std::os::unix::fs::PermissionsExt;
	let directory = tempfile::tempdir().unwrap();
	let setting = Setting::new(directory.path().join("lib/bluetooth.json"));
	let window = Window::new(directory.path().join("lib/window.json"), BOOT);
	setting.set_on(false).unwrap();
	window.set(Some(5)).unwrap();
	let mode = |at: &str| {
		std::fs::metadata(directory.path().join(at))
			.unwrap()
			.permissions()
			.mode() & 0o777
	};
	assert_eq!(mode("lib/bluetooth.json"), 0o600);
	assert_eq!(mode("lib/window.json"), 0o600);
	assert_eq!(mode("lib"), 0o700);
}

/// The device reports whether Bluetooth is on, and the window's time left stamped with its press
/// (NFO, "Bluetooth").
#[tokio::test]
async fn the_feed_reports_bluetooth_and_the_window() {
	let rig = Rig::new();
	let entries = rig.load().entries(5);
	assert_eq!(entries.len(), 1);
	assert_eq!(entries[0].name, "bluetooth");
	assert_eq!(entries[0].value, Some(serde_json::json!("on")));
	assert_eq!(entries[0].status(), Some("passed"));

	rig.setting.set_on(false).unwrap();
	let bluetooth = rig.load();
	bluetooth.press();
	let opened = bluetooth.state().window.unwrap();
	let entries = bluetooth.entries(opened + 30_000);
	assert_eq!(entries[0].value, Some(serde_json::json!("off")));
	assert_eq!(entries[0].status(), Some("warning"));
	assert_eq!(entries[1].name, "bluetooth-window-left");
	assert_eq!(entries[1].at, opened);
	assert_eq!(entries[1].value, Some(serde_json::json!(600.0)));
}

/// The next message on `client`.
async fn next(client: &mut (impl futures::AsyncRead + Unpin)) -> Message {
	let raw = tokio::time::timeout(Duration::from_secs(1), read_message(client))
		.await
		.unwrap()
		.unwrap()
		.unwrap();
	match read::<Message>(&raw).unwrap() {
		Reading::Message(message) => message,
		other => panic!("{other:?}"),
	}
}

fn acts(names: &[&str]) -> Message {
	Message::BluetoothActs {
		acts: names.iter().map(|&name| name.to_owned()).collect(),
	}
}

/// The stream lists the acts, sends them again when they change, and accepts an act it listed
/// (BTC, "The exchange").
#[tokio::test]
async fn the_stream_lists_acts_and_follows_changes() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let bluetooth = rig.load();
	let (client, device) = tokio::io::duplex(1 << 14);
	let serving = {
		let bluetooth = bluetooth.clone();
		tokio::spawn(async move {
			let mut device = device.compat();
			serve(&mut device, &bluetooth, &Peer::default()).await
		})
	};
	let mut client = client.compat();

	assert_eq!(next(&mut client).await, acts(&[]));
	bluetooth.press();
	assert_eq!(next(&mut client).await, acts(&["turn-off", "turn-on"]));

	let ask = Message::BluetoothAct {
		act: "turn-on".to_owned(),
	};
	write_message(&mut client, &ask.to_json()).await.unwrap();
	let seen = [next(&mut client).await, next(&mut client).await];
	assert!(seen.contains(&Message::BluetoothAccepted));
	assert!(seen.contains(&acts(&["turn-off"])));

	write_message(&mut client, &ask.to_json()).await.unwrap();
	assert!(matches!(
		next(&mut client).await,
		Message::CannotAct { at, .. } if at == "$['act']"
	));
	serving.abort();
}

/// A press while Bluetooth is on is dropped rather than deferred: turning Bluetooth off does not
/// then open a window, and only a press made while it is off does (BTC, "The window").
#[tokio::test]
async fn a_press_while_bluetooth_is_on_is_dropped_not_deferred() {
	let rig = Rig::new();
	let bluetooth = rig.load();
	let (button, presser) = crate::button::Fake::new();
	tokio::spawn(bluetooth.clone().watch(button));

	presser.press();
	tokio::time::sleep(Duration::from_millis(50)).await;
	assert_eq!(
		bluetooth.state().window,
		None,
		"a press while on is ignored"
	);

	let session = rig.controller.session();
	// Carrying the acceptance out is the device going away, as serving the stream does.
	bluetooth
		.ask("turn-off", &Peer::default())
		.expect("accepted")
		.carry_out();
	drop(session);
	until("turning off goes away and lets the slot go", || {
		rig.controller.busy().is_none()
	})
	.await;

	tokio::time::sleep(Duration::from_millis(50)).await;
	assert_eq!(
		bluetooth.state().window,
		None,
		"the press made while Bluetooth was on does not open a window once it is off"
	);

	presser.press();
	until("a press while off opens a window", || {
		bluetooth.state().window.is_some()
	})
	.await;
}

/// A device whose Bluetooth is off still powers off for a low battery. While turning off is going
/// away the shutdown is not begun, which the supply watcher asks for again a minute later (BTC, LOW).
#[tokio::test]
async fn a_low_battery_still_powers_off_a_device_whose_bluetooth_is_off() {
	struct Recording(Arc<Mutex<Vec<PowerAct>>>);
	impl System for Recording {
		fn carry_out(&self, act: PowerAct) -> anyhow::Result<()> {
			self.0.lock().unwrap().push(act);
			Ok(())
		}
	}
	let carried = Arc::new(Mutex::new(Vec::new()));
	let controller = Controller::new(
		vec![PowerAct::PowerOff],
		Arc::new(Recording(carried.clone())),
		Box::new(|| Box::pin(async {})),
	);
	let rig = Rig::new();
	let bluetooth = Bluetooth::load(
		rig.setting.clone(),
		rig.window.clone(),
		controller.clone(),
		rig.clock.clone(),
	);

	let session = controller.session();
	bluetooth
		.ask("turn-off", &Peer::default())
		.expect("accepted")
		.carry_out();
	assert!(matches!(
		controller.low_battery(|| {}),
		Err(crate::power::NotBegun::AlreadyGoing(TURNED_OFF))
	));

	drop(session);
	tokio::time::timeout(Duration::from_secs(1), async {
		while controller.busy().is_some() {
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
	})
	.await
	.expect("turning off goes away and lets the slot go");
	assert!(!bluetooth.state().on_air());

	controller.low_battery(|| {}).unwrap();
	tokio::time::timeout(Duration::from_secs(1), async {
		while carried.lock().unwrap().is_empty() {
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
	})
	.await
	.expect("the device powers off");
	assert_eq!(*carried.lock().unwrap(), vec![PowerAct::PowerOff]);
}

/// A stream whose writes fail once the link is broken, so an acceptance cannot be delivered.
struct Broken<S> {
	inner: S,
	broken: Arc<std::sync::atomic::AtomicBool>,
}

impl<S: futures::AsyncRead + Unpin> futures::AsyncRead for Broken<S> {
	fn poll_read(
		mut self: std::pin::Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &mut [u8],
	) -> std::task::Poll<std::io::Result<usize>> {
		std::pin::Pin::new(&mut self.inner).poll_read(cx, buf)
	}
}

impl<S: futures::AsyncWrite + Unpin> futures::AsyncWrite for Broken<S> {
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

/// Wait for `settled` to hold, or say what it never did. Longer than any timeout the code under
/// test waits out, so what fires first is never the test's own patience.
async fn until(what: &str, mut settled: impl FnMut() -> bool) {
	tokio::time::timeout(Duration::from_secs(30), async {
		while !settled() {
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
	})
	.await
	.unwrap_or_else(|_| panic!("{what}"));
}

/// A turn-off whose acceptance cannot be written still goes away and lets the going-away slot go,
/// so the USER button can still put the device back on the air (BTC, "Turning off").
#[tokio::test]
async fn a_turn_off_whose_answer_is_not_delivered_lets_the_slot_go() {
	let rig = Rig::new();
	let bluetooth = rig.load();
	let mut feed = rig.controller.feed();
	let broken = Arc::new(std::sync::atomic::AtomicBool::new(false));
	let (client, device) = tokio::io::duplex(1 << 14);
	let serving = {
		let bluetooth = bluetooth.clone();
		let device = Broken {
			inner: device.compat(),
			broken: broken.clone(),
		};
		tokio::spawn(async move {
			let mut device = device;
			serve(&mut device, &bluetooth, &Peer::default()).await
		})
	};
	let mut client = client.compat();
	assert_eq!(next(&mut client).await, acts(&["turn-off"]));

	broken.store(true, Ordering::SeqCst);
	let ask = Message::BluetoothAct {
		act: "turn-off".to_owned(),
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
	assert!(!bluetooth.state().on, "the change was kept");
	// spec: BTC every connection is ended once turn-off is accepted, whatever the asking client sees
	until("the feeds are told", || {
		feed.going().now_or_never().is_some()
	})
	.await;
	feed.told();
	until("the going-away slot is let go", || {
		rig.controller.busy().is_none()
	})
	.await;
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

/// A turn-off whose acceptance the peer never reads still goes away and lets the going-away slot
/// go, so a peer that holds its link open and stops reading cannot keep the device off the air and
/// deny the operator the USER button (BTC, "Turning off").
#[tokio::test(start_paused = true)]
async fn a_turn_off_whose_answer_stalls_lets_the_slot_go() {
	let rig = Rig::new();
	let bluetooth = rig.load();
	let mut feed = rig.controller.feed();
	let stalled = Arc::new(AtomicBool::new(false));
	let (client, device) = tokio::io::duplex(1 << 14);
	let serving = {
		let bluetooth = bluetooth.clone();
		let mut device = Stalled {
			inner: device.compat(),
			stalled: stalled.clone(),
		};
		tokio::spawn(async move { serve(&mut device, &bluetooth, &Peer::default()).await })
	};
	let mut client = client.compat();
	assert_eq!(next(&mut client).await, acts(&["turn-off"]));

	// The peer asks, and then never reads another byte.
	stalled.store(true, Ordering::SeqCst);
	let ask = Message::BluetoothAct {
		act: "turn-off".to_owned(),
	};
	write_message(&mut client, &ask.to_json()).await.unwrap();

	until("the feeds are told", || {
		feed.going().now_or_never().is_some()
	})
	.await;
	feed.told();
	until("the going-away slot is let go", || {
		rig.controller.busy().is_none()
	})
	.await;
	serving.abort();
}

/// A turn-off is gone away with though the stream task is dropped while the acceptance is still
/// being written, so a client that goes away mid-answer never leaves the device off the air with
/// the other clients still connected (BTC, "Turning off").
#[tokio::test]
async fn a_turn_off_whose_stream_is_cancelled_mid_answer_still_goes_away() {
	let rig = Rig::new();
	let bluetooth = rig.load();
	let mut feed = rig.controller.feed();
	let stalled = Arc::new(AtomicBool::new(false));
	let (client, device) = tokio::io::duplex(1 << 14);
	let serving = {
		let bluetooth = bluetooth.clone();
		let mut device = Stalled {
			inner: device.compat(),
			stalled: stalled.clone(),
		};
		tokio::spawn(async move { serve(&mut device, &bluetooth, &Peer::default()).await })
	};
	let mut client = client.compat();
	assert_eq!(next(&mut client).await, acts(&["turn-off"]));

	// The peer asks, and then never reads another byte.
	stalled.store(true, Ordering::SeqCst);
	let ask = Message::BluetoothAct {
		act: "turn-off".to_owned(),
	};
	write_message(&mut client, &ask.to_json()).await.unwrap();
	tokio::time::sleep(Duration::from_millis(100)).await;

	// The client disconnects, dropping the whole of the future serving it.
	serving.abort();
	assert!(!bluetooth.state().on, "the change was kept");
	// spec: BTC every connection is ended once turn-off is accepted, whatever the asking client sees
	until("the feeds are told", || {
		feed.going().now_or_never().is_some()
	})
	.await;
	feed.told();
	until("the going-away slot is let go", || {
		rig.controller.busy().is_none()
	})
	.await;
}

/// A press while the device is going away opens no window, so the controller and the window give
/// one answer to whether the device is to be on the air (BTC, CTL).
#[tokio::test]
async fn a_press_while_the_device_is_going_away_opens_no_window() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let _session = rig.controller.session();
	let bluetooth = rig.load();
	let _rebooting = rig
		.controller
		.hold(Going {
			act: Away::Power(PowerAct::Reboot),
			cause: Cause::ManualControl,
		})
		.unwrap();

	bluetooth.press();
	assert_eq!(bluetooth.state(), off(None), "no window is opened");
	assert!(
		!bluetooth.state().on_air(),
		"the device going away stays off the air"
	);
}

/// A window whose end finds the going-away slot already held still ends, rather than staying open
/// on the strength of a power act it cannot announce (BTC, "The window").
#[tokio::test]
async fn a_window_ends_even_where_the_going_away_slot_is_held() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let _session = rig.controller.session();
	let bluetooth = rig.load();
	bluetooth.press();
	let opened = bluetooth.state().window.expect("a window is open");

	let _rebooting = rig
		.controller
		.hold(Going {
			act: Away::Power(PowerAct::Reboot),
			cause: Cause::ManualControl,
		})
		.unwrap();
	rig.advance(WINDOW);
	bluetooth.end_window(opened);
	assert_eq!(bluetooth.state(), off(None), "the window ended");
	assert_eq!(rig.window.opened().unwrap(), None, "and is not kept");
}

/// A turn-off whose window cannot be let go is refused rather than half kept, so a restart cannot
/// find the setting off and the window still open and put the device back on the air with no press
/// (BTC, "The exchange", "Turning off").
#[tokio::test]
async fn a_turn_off_whose_window_cannot_be_let_go_is_refused() {
	let directory = tempfile::tempdir().unwrap();
	let setting = Setting::new(directory.path().join("lib/bluetooth.json"));
	let window = Window::new(directory.path().join("lib/window.json"), BOOT);
	setting.set_on(false).unwrap();
	let (clock, now) = clock(1_000_000);
	let controller = controller();
	let bluetooth = Bluetooth::load(setting.clone(), window.clone(), controller.clone(), clock);
	bluetooth.press();
	let opened = bluetooth.state().window.expect("a window is open");
	assert_eq!(opened, now.load(Ordering::SeqCst));

	// The window's file cannot be removed while it is a directory with something in it.
	std::fs::remove_file(directory.path().join("lib/window.json")).unwrap();
	std::fs::create_dir(directory.path().join("lib/window.json")).unwrap();
	std::fs::write(directory.path().join("lib/window.json/held"), b"").unwrap();

	let refused = bluetooth.ask("turn-off", &Peer::default()).unwrap_err();
	assert_eq!(refused.at, "$");
	assert_eq!(refused.reason, "the device could not keep the change");
	assert!(
		!setting.on().unwrap(),
		"the setting was already off and is not what the refusal half-kept"
	);
	assert_eq!(controller.busy(), None, "the going-away slot is let go");
	assert_eq!(
		bluetooth.state().window,
		Some(opened),
		"the window the act could not end is still the one open"
	);
}

/// A kept window stamped ahead of the device's uptime is discarded rather than extending the ten
/// minutes without bound, whatever the file says (BTC, "The window").
#[tokio::test]
async fn a_window_stamped_ahead_of_the_uptime_is_discarded() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let now = rig.now.load(Ordering::SeqCst);
	// A stamp no uptime of this boot has reached yet.
	rig.window.set(Some(now + 60 * 60 * 1000)).unwrap();

	let bluetooth = rig.load();
	assert_eq!(bluetooth.state(), off(None), "no window is held open");
	assert!(!bluetooth.state().on_air());
	assert_eq!(rig.window.opened().unwrap(), None, "and it is let go");
}

/// A window kept in an earlier boot has ended, however little of it had run, so a reboot ends a
/// window as a restart of bliti does not (BTC, "The window").
#[tokio::test]
async fn a_window_kept_in_an_earlier_boot_is_not_held_open() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let now = rig.now.load(Ordering::SeqCst);
	let path = rig._directory.path().join("lib/window.json");
	Window::new(&path, "an-earlier-boot")
		.set(Some(now))
		.unwrap();

	let bluetooth = rig.load();
	assert_eq!(bluetooth.state(), off(None), "no window is held open");
	assert!(!bluetooth.state().on_air());
}

/// A device that cannot tell which boot it is in keeps no window, since a window it kept could not be
/// told from one of an earlier boot (BTC, "The window").
#[test]
fn a_window_cannot_be_kept_without_knowing_the_boot() {
	let directory = tempfile::tempdir().unwrap();
	let unknown = Window::of_an_unknown_boot(directory.path().join("window.json"));
	assert!(unknown.set(Some(5)).is_err());
	assert!(unknown.opened().is_err());
	unknown
		.set(None)
		.expect("letting a window go needs no boot");
}

/// The time a window has left is never more than the window's length.
#[tokio::test(start_paused = true)]
async fn a_window_never_has_longer_left_than_the_window() {
	let rig = Rig::new();
	rig.setting.set_on(false).unwrap();
	let start = tokio::time::Instant::now();
	let clock: Clock = Arc::new(move || Some(start.elapsed().as_millis() as u64));
	let bluetooth = Bluetooth::load(
		rig.setting.clone(),
		rig.window.clone(),
		rig.controller.clone(),
		clock,
	);
	bluetooth.press();
	// A stamp an hour ahead, as a window kept across a restart could carry.
	let ahead = tokio::time::Instant::now()
		.duration_since(start)
		.as_millis() as u64
		+ 60 * 60 * 1000;
	bluetooth.inner.state.send_replace(State {
		on: false,
		window: Some(ahead),
	});
	tokio::spawn(bluetooth.clone().keep_window());

	tokio::time::sleep(WINDOW + Duration::from_secs(1)).await;
	assert_eq!(
		bluetooth.state(),
		off(None),
		"the window ended within its own length"
	);
}
