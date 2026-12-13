//! Turning the device's Bluetooth off and back on, and the window a press of the USER button opens
//! while it is off.
//!
//! Behaviour is specified in `.workhorse/specs/control/bluetooth.md` (BTC). Turning Bluetooth off,
//! and a window ending, go away through the power [`Controller`], which tells every `default` feed
//! and ends every connection, and holds the one slot a power act would also take.

use std::{
	fmt,
	io::Error,
	pin::pin,
	sync::{Arc, Mutex, MutexGuard, PoisonError},
	time::Duration,
};

use bliti_core::channel::{
	config::{Segment, path},
	envelope::{Reading, read},
	messages::Message,
	readings::Entry,
	stream::{read_message, write_message},
};
use futures::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::sync::{mpsc, watch};

use crate::{
	power::{Away, Cause, Controller, Going, Slot},
	provision::button::Button,
	session::{Peer, SessionError},
};

pub use self::store::{Setting, Window};

pub mod store;

/// How long a press of the USER button puts a device whose Bluetooth is off on the air.
pub const WINDOW: Duration = Duration::from_secs(10 * 60);

/// Milliseconds since boot, which the window is kept and judged by, and nothing where the device
/// cannot tell how long it has been running.
pub type Clock = Arc<dyn Fn() -> Option<u64> + Send + Sync>;

/// Whether Bluetooth is on, and the window open now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
	/// Whether the device's Bluetooth is on.
	pub on: bool,
	/// When the window open now was opened or last restarted, in milliseconds since boot.
	pub window: Option<u64>,
}

impl State {
	/// Whether the device is to advertise and take connections.
	pub fn on_air(self) -> bool {
		self.on || self.window.is_some()
	}

	/// The acts the device can carry out now (BTC, "The acts").
	pub fn acts(self) -> Vec<Act> {
		match (self.on, self.window) {
			(true, _) => vec![Act::TurnOff],
			(false, Some(_)) => vec![Act::TurnOff, Act::TurnOn],
			(false, None) => Vec::new(),
		}
	}
}

/// Something a client can ask of the device's Bluetooth (BTC, "The acts").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
	TurnOff,
	TurnOn,
}

impl Act {
	pub fn name(self) -> &'static str {
		match self {
			Self::TurnOff => "turn-off",
			Self::TurnOn => "turn-on",
		}
	}

	pub fn from_name(name: &str) -> Option<Self> {
		[Self::TurnOff, Self::TurnOn]
			.into_iter()
			.find(|act| act.name() == name)
	}
}

impl fmt::Display for Act {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.name())
	}
}

/// Why an act asked for is not taken: the part of the `bluetooth-act` at fault, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CannotAct {
	at: String,
	reason: String,
}

/// An act accepted, made and kept, which is not finished until this goes away.
///
/// Dropping it ends every connection where the act asks for that, whether or not the acceptance
/// reached the client that asked, so the going-away slot an act took is never stranded (BTC,
/// "Turning off").
#[must_use = "dropping the acceptance is what ends every connection"]
pub struct Accepted {
	act: Act,
	/// The going-away slot, where the act took one, which going away lets go.
	slot: Option<Slot>,
}

impl Accepted {
	/// The act accepted.
	pub fn act(&self) -> Act {
		self.act
	}
}

impl fmt::Debug for Accepted {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Accepted").field("act", &self.act).finish()
	}
}

impl Drop for Accepted {
	fn drop(&mut self) {
		if let Some(slot) = self.slot.take() {
			slot.go();
		}
	}
}

const TURNED_OFF: Going = Going {
	act: Away::BluetoothOff,
	cause: Cause::ManualControl,
};

const WINDOW_ENDED: Going = Going {
	act: Away::BluetoothOff,
	cause: Cause::WindowEnded,
};

/// The device's Bluetooth, shared by every session, the USER button and the window's timer.
#[derive(Clone)]
pub struct Bluetooth {
	inner: Arc<Inner>,
}

struct Inner {
	setting: Setting,
	window: Window,
	controller: Controller,
	clock: Clock,
	state: watch::Sender<State>,
	/// Held across a change and the write that keeps it, so two changes never interleave.
	changing: Mutex<()>,
	/// The directory a test keeps its files in, removed with the last handle to this.
	#[cfg(test)]
	directory: Option<tempfile::TempDir>,
}

impl Bluetooth {
	/// The device's Bluetooth as it was kept, with a window that has run out while bliti was not
	/// running let go.
	pub fn load(setting: Setting, window: Window, controller: Controller, clock: Clock) -> Self {
		// spec: BTC a setting that cannot be read holds Bluetooth off. Only a device that has never
		// been turned off, whose setting is absent, holds it on: an unreadable or unparseable file
		// would otherwise put a device back on the air that somebody took off it.
		let on = setting.on().unwrap_or_else(|err| {
			tracing::error!(%err, "cannot read whether Bluetooth is off; holding it off");
			false
		});
		let kept = window.opened().unwrap_or_else(|err| {
			tracing::warn!(%err, "cannot read the window; holding none open");
			None
		});
		// spec: BTC a device that cannot tell how long it has been running holds no window open. What
		// is kept is left alone, since nothing here can tell whether it has run out.
		let now = clock();
		if now.is_none() {
			tracing::error!(
				"cannot tell how long the device has been running; holding no window open"
			);
		}
		let open = now.and_then(|now| kept.filter(|&opened| !on && now < deadline(opened)));
		if now.is_some()
			&& open != kept
			&& let Err(err) = window.set(None)
		{
			tracing::warn!(%err, "cannot let go of a window that has run out");
		}
		let state = State { on, window: open };
		tracing::info!(on, window_open = open.is_some(), "Bluetooth");
		Self {
			inner: Arc::new(Inner {
				setting,
				window,
				controller,
				clock,
				state: watch::Sender::new(state),
				changing: Mutex::new(()),
				#[cfg(test)]
				directory: None,
			}),
		}
	}

	/// Bluetooth on, kept in a directory of its own that goes when the last handle to this does.
	#[cfg(test)]
	pub fn testing(controller: Controller) -> Self {
		let directory = tempfile::tempdir().unwrap();
		let mut bluetooth = Self::load(
			Setting::new(directory.path().join("bluetooth.json")),
			Window::new(directory.path().join("window.json")),
			controller,
			Arc::new(crate::facts::Facts::since_boot_read),
		);
		Arc::get_mut(&mut bluetooth.inner)
			.expect("the handle is the only one")
			.directory = Some(directory);
		bluetooth
	}

	/// Whether Bluetooth is on, and the window open now.
	pub fn state(&self) -> State {
		*self.inner.state.borrow()
	}

	/// Every change of state, from the one now.
	pub fn changes(&self) -> watch::Receiver<State> {
		self.inner.state.subscribe()
	}

	fn changing(&self) -> MutexGuard<'_, ()> {
		self.inner
			.changing
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
	}

	/// A press of the USER button: open the window, or restart it, where Bluetooth is off (BTC,
	/// "The window").
	pub fn press(&self) {
		let _changing = self.changing();
		let state = self.state();
		// spec: BTC a press while Bluetooth is on is ignored
		if state.on {
			tracing::debug!("USER button pressed while Bluetooth is on; ignored");
			return;
		}
		// spec: BTC a device that cannot tell how long it has been running opens no window, since
		// nothing could then tell when it ran out.
		let Some(opened) = (self.inner.clock)() else {
			tracing::error!(
				"cannot tell how long the device has been running; the USER button opens no window"
			);
			return;
		};
		if let Err(err) = self.inner.window.set(Some(opened)) {
			tracing::warn!(%err, "cannot keep the window; a restart of bliti will end it");
		}
		if state.window.is_some() {
			tracing::info!(
				minutes = WINDOW.as_secs() / 60,
				"USER button pressed; window restarted"
			);
		} else {
			tracing::info!(
				minutes = WINDOW.as_secs() / 60,
				"USER button pressed; window opened"
			);
		}
		self.inner.state.send_replace(State {
			on: false,
			window: Some(opened),
		});
	}

	/// Open or restart the window on every press of `button`, for as long as the daemon runs. The
	/// button is read only while Bluetooth is off, since a press while it is on is ignored.
	pub async fn watch(self, mut button: impl Button) {
		let mut changes = self.changes();
		loop {
			if changes.wait_for(|state| !state.on).await.is_err() {
				return;
			}
			tokio::select! {
				() = button.pressed() => self.press(),
				() = async { let _ = changes.wait_for(|state| state.on).await; } => {}
			}
		}
	}

	/// End each window as its time runs out, for as long as the daemon runs.
	pub async fn keep_window(self) {
		let mut changes = self.changes();
		loop {
			let window = changes.borrow_and_update().window;
			let Some(opened) = window else {
				if changes.changed().await.is_err() {
					return;
				}
				continue;
			};
			// A clock that cannot be read ends the window at once rather than holding it open.
			let left = match (self.inner.clock)() {
				Some(now) => deadline(opened).saturating_sub(now),
				None => 0,
			};
			tokio::select! {
				() = tokio::time::sleep(Duration::from_millis(left)) => self.end_window(opened),
				changed = changes.changed() => if changed.is_err() {
					return;
				},
			}
		}
	}

	/// End the window opened at `opened`, where it is still the one open and its time is up.
	fn end_window(&self, opened: u64) {
		{
			let _changing = self.changing();
			if self.state().window != Some(opened)
				|| (self.inner.clock)().is_some_and(|now| now < deadline(opened))
			{
				return;
			}
			if let Err(err) = self.inner.window.set(None) {
				tracing::warn!(%err, "cannot let go of the window that ended");
			}
			tracing::info!("window ended; going off the air");
			self.inner.state.send_replace(State {
				on: false,
				window: None,
			});
		}
		// spec: BTC a window's end ends every connection, with cause window-ended
		match self.inner.controller.hold(WINDOW_ENDED) {
			Ok(slot) => slot.go(),
			Err(already) => {
				tracing::info!(act = %already.act, "the window ended while the device is already going away")
			}
		}
	}

	/// Settle what to answer a `bluetooth-act`, logging it with the client that asked (BTC,
	/// "Logging"). An act accepted has been made and kept by the time this returns.
	fn ask(&self, name: &str, peer: &Peer) -> Result<Accepted, CannotAct> {
		let (client, client_version) = peer.named();
		let answer = self.decide(name);
		match &answer {
			Ok(accepted) => {
				let act = accepted.act();
				tracing::info!(%act, %client, %client_version, "Bluetooth act asked for and accepted");
			}
			Err(CannotAct { at, reason }) => {
				tracing::info!(act = %name, %client, %client_version, %at, %reason, "Bluetooth act asked for and refused");
			}
		}
		answer
	}

	fn decide(&self, name: &str) -> Result<Accepted, CannotAct> {
		let _changing = self.changing();
		let state = self.state();
		let Some(act) = Act::from_name(name).filter(|act| state.acts().contains(act)) else {
			return Err(CannotAct {
				at: path(&[Segment::Name("act")]),
				reason: format!("this device cannot {name} now"),
			});
		};
		let controller = &self.inner.controller;
		let already = |going: Going| CannotAct {
			at: path(&[]),
			reason: format!("the device is already {}", going.doing()),
		};
		// spec: BTC the refusal says the change could not be kept, and no more: what the device's
		// filesystem is doing is nothing the peer asked for or can act on, and the log line has it.
		let unkept = |err: Error| {
			tracing::error!(%act, %err, "cannot keep the Bluetooth change asked for");
			CannotAct {
				at: path(&[]),
				reason: "the device could not keep the change".to_owned(),
			}
		};
		let setting = &self.inner.setting;
		// The slot is let go again where the change cannot be kept, since it is dropped unanswered.
		let slot = match act {
			Act::TurnOff => {
				let slot = controller.hold(TURNED_OFF).map_err(already)?;
				// spec: BTC the change is kept before it is accepted, and refused where it cannot be
				setting.set_on(false).map_err(unkept)?;
				Some(slot)
			}
			Act::TurnOn => {
				if let Some(going) = controller.busy() {
					return Err(already(going));
				}
				setting.set_on(true).map_err(unkept)?;
				None
			}
		};
		if let Err(err) = self.inner.window.set(None) {
			tracing::warn!(%err, "cannot let go of the window the act ended");
		}
		self.inner.state.send_replace(State {
			on: act == Act::TurnOn,
			window: None,
		});
		Ok(Accepted { act, slot })
	}

	/// What the device reports of its Bluetooth on the `default` feed (NFO, "Bluetooth").
	pub fn entries(&self, at: u64) -> Vec<Entry> {
		let state = self.state();
		let mut entries = vec![if state.on {
			Entry::text(at, "bluetooth", "on")
		} else {
			Entry::text(at, "bluetooth", "off")
				.warning("the device goes off the air when the window ends")
		}];
		// Stamped with the press and carrying the whole window, so it is the same until the next press
		// and is sent again only then.
		if let Some(opened) = state.window {
			entries.push(Entry::duration(
				opened,
				"bluetooth-window-left",
				WINDOW.as_secs_f64(),
			));
		}
		entries
	}
}

fn deadline(opened: u64) -> u64 {
	opened.saturating_add(WINDOW.as_millis() as u64)
}

/// Serve a Bluetooth stream a client opened with `bluetooth`, until it ends (BTC, "The exchange").
pub async fn serve<S>(
	stream: &mut S,
	bluetooth: &Bluetooth,
	peer: &Peer,
) -> Result<(), SessionError>
where
	S: AsyncRead + AsyncWrite + Unpin,
{
	let (mut reader, mut writer) = stream.split();
	let mut changes = bluetooth.changes();
	let mut listed = changes.borrow_and_update().acts();
	send(&mut writer, &acts_message(&listed)).await?;

	// Read in a future of its own, so a message half read is never abandoned for another event.
	let (received, mut messages) = mpsc::unbounded_channel();
	let mut reading = pin!(async move {
		loop {
			match read_message(&mut reader).await {
				Ok(Some(raw)) => {
					if received.send(Ok(raw)).is_err() {
						return;
					}
				}
				Ok(None) => return,
				Err(err) => {
					let _ = received.send(Err(err));
					return;
				}
			}
		}
	});
	let mut reading_done = false;

	loop {
		tokio::select! {
			() = &mut reading, if !reading_done => reading_done = true,

			message = messages.recv() => {
				let Some(message) = message else {
					return Ok(());
				};
				let raw = message.map_err(|err| SessionError::Fault(err.to_string()))?;
				match read::<Message>(&raw) {
					Ok(Reading::Message(Message::BluetoothAct { act })) => match bluetooth.ask(&act, peer) {
						Ok(accepted) => {
							let answer = send(&mut writer, &Message::BluetoothAccepted).await;
							// Ends every connection where the act asks for that, whether or not the
							// answer got through, so neither half of the act is ever forgotten.
							drop(accepted);
							answer?;
						}
						Err(CannotAct { at, reason }) => {
							send(&mut writer, &Message::CannotAct { act, at, reason }).await?;
						}
					},
					Ok(Reading::Message(Message::Hello { name, version })) => {
						tracing::info!(client = %name, client_version = %version, "client named itself");
						peer.name(name, version);
					}
					Ok(Reading::Message(_)) => {
						// Nothing a Bluetooth stream does anything about, which MSG makes a no-op.
						tracing::debug!("a message the Bluetooth stream has nothing to do about");
					}
					Ok(Reading::Skipped(skip)) => tracing::debug!(%skip, "message passed over"),
					Ok(Reading::Refused(refusal)) => tracing::warn!(%refusal, "message refused"),
					Err(fault) => {
						tracing::warn!(%fault, "protocol fault; closing the stream");
						return Err(SessionError::Fault(fault.to_string()));
					}
				}
			}

			changed = changes.changed() => {
				if changed.is_err() {
					return Ok(());
				}
				// spec: BTC the acts are sent again each time they change
				let now = changes.borrow_and_update().acts();
				if now != listed {
					send(&mut writer, &acts_message(&now)).await?;
					listed = now;
				}
			}
		}
	}
}

fn acts_message(acts: &[Act]) -> Message {
	Message::BluetoothActs {
		acts: acts.iter().map(|act| act.name().to_owned()).collect(),
	}
}

async fn send<S: AsyncWrite + Unpin>(
	stream: &mut S,
	message: &Message,
) -> Result<(), SessionError> {
	write_message(stream, &message.to_json())
		.await
		.map_err(|err| SessionError::Stream(err.to_string()))
}

#[cfg(test)]
mod tests;
