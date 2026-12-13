//! Restarting, rebooting and powering off at a client's request or for a low battery, and telling
//! every client first.
//!
//! Behaviour is specified in `.workhorse/specs/control/power.md` (CTL), and the low-battery
//! shutdown's way in by `.workhorse/specs/battery/shutdown.md` (LOW). One [`Controller`] serves
//! every session and the supply watcher, so the first act accepted anywhere is the one carried out.
//! Accepting one runs the whole of going away: every open `default` feed is told, every session is
//! ended, the connections under them are dropped, and only then is the act carried out.
//!
//! Turning Bluetooth off goes away the same way (BTC), and holds the same one slot while it does,
//! so a power act and a Bluetooth act are each refused while the other is under way. The device is
//! still running once Bluetooth is off, so the slot is let go then.

use std::{
	fmt,
	sync::{Arc, Mutex, PoisonError},
	time::Duration,
};

use bliti_core::channel::{
	config::{Segment, path},
	envelope::{Reading, read},
	messages::Message,
	stream::{read_message, write_message},
};
use futures::{AsyncRead, AsyncWrite, future::BoxFuture};
use tokio::{runtime::Handle, sync::watch};
use tracing::Instrument;

use crate::session::{Peer, SessionError};

#[cfg(target_os = "linux")]
pub mod systemd;

/// How long every open feed has to hand `going-away` to its link before the sessions are ended
/// regardless (CTL, "Going away").
const TELL_TIMEOUT: Duration = Duration::from_secs(2);

/// How long every session has to close its connection before the links are dropped regardless.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

/// How long an acceptance has to be handed to the link before the act is carried out regardless.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);

/// Something a client can ask a device to do (CTL, "The acts").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
	/// Stop bliti and start it again, leaving the rest of the system running.
	Restart,
	/// Restart the whole system.
	Reboot,
	/// Shut the system down, to stay off.
	PowerOff,
}

impl Act {
	/// The act's wire name.
	pub fn name(self) -> &'static str {
		match self {
			Self::Restart => "restart",
			Self::Reboot => "reboot",
			Self::PowerOff => "power-off",
		}
	}

	/// The act a wire name names, where it names one this build knows.
	pub fn from_name(name: &str) -> Option<Self> {
		[Self::Restart, Self::Reboot, Self::PowerOff]
			.into_iter()
			.find(|act| act.name() == name)
	}

	/// What a device carrying the act out is doing, for a refusal to say.
	fn doing(self) -> &'static str {
		match self {
			Self::Restart => "restarting",
			Self::Reboot => "rebooting",
			Self::PowerOff => "powering off",
		}
	}
}

impl fmt::Display for Act {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.name())
	}
}

/// What a device going away is about to do, as `going-away` names it (CTL, BTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Away {
	/// Carry out a power act.
	Power(Act),
	/// Turn its Bluetooth off, or end the window that has it on the air (BTC).
	BluetoothOff,
}

impl Away {
	/// The wire name `going-away` carries as `act`.
	pub fn name(self) -> &'static str {
		match self {
			Self::Power(act) => act.name(),
			Self::BluetoothOff => "bluetooth-off",
		}
	}

	fn doing(self) -> &'static str {
		match self {
			Self::Power(act) => act.doing(),
			Self::BluetoothOff => "turning Bluetooth off",
		}
	}
}

impl From<Act> for Away {
	fn from(act: Act) -> Self {
		Self::Power(act)
	}
}

impl fmt::Display for Away {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.name())
	}
}

/// Why a device is going away (CTL, "Going away").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
	/// A client asked for the act, on a power stream or a Bluetooth stream.
	ManualControl,
	/// The device is powering off before its battery runs out (LOW).
	LowBattery,
	/// The window a press of the USER button opened has ended (BTC).
	WindowEnded,
}

impl Cause {
	/// The cause's wire name.
	pub fn name(self) -> &'static str {
		match self {
			Self::ManualControl => "manual-control",
			Self::LowBattery => "low-battery",
			Self::WindowEnded => "window-ended",
		}
	}
}

impl fmt::Display for Cause {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.name())
	}
}

/// An act accepted, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Going {
	/// What the device is about to do.
	pub act: Away,
	/// Why.
	pub cause: Cause,
}

impl Going {
	/// What the device is doing, for a refusal to say.
	pub fn doing(self) -> String {
		match self.cause {
			Cause::ManualControl | Cause::WindowEnded => self.act.doing().to_owned(),
			Cause::LowBattery => format!("{} for a low battery", self.act.doing()),
		}
	}
}

/// Why a low-battery shutdown was not begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotBegun {
	/// Powering off is not among the acts this device can carry out.
	CannotPowerOff,
	/// An act was accepted first, and is the one carried out (LOW).
	AlreadyGoing(Going),
}

impl fmt::Display for NotBegun {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::CannotPowerOff => f.write_str("this device cannot power off"),
			Self::AlreadyGoing(going) => write!(f, "the device is already {}", going.doing()),
		}
	}
}

/// Why an act asked for is not taken: the part of the `act` at fault, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CannotAct {
	at: String,
	reason: String,
}

/// An act accepted, of [CTL](Act) or of [BTC](crate::bluetooth::Act), which is not carried out
/// until [`Accepted::carry_out`].
///
/// Dropping it instead lets the going-away slot the act took go again, as dropping a [`Slot`]
/// does, so an acceptance let go on any path between here and the act leaves no slot stranded and
/// every later act refused. Call `carry_out` whether or not the acceptance reached the client that
/// asked: it is the other half of the act, which the asking client not hearing does not undo.
#[must_use = "an acceptance dropped rather than carried out never goes away"]
pub struct Accepted<A> {
	act: A,
	/// The going-away slot the act took, where it took one, which going away lets go.
	slot: Option<Slot>,
}

impl<A: Copy> Accepted<A> {
	/// An act accepted, holding `slot` where it took one.
	pub(crate) fn new(act: A, slot: Option<Slot>) -> Self {
		Self { act, slot }
	}

	/// The act accepted.
	pub fn act(&self) -> A {
		self.act
	}

	/// Go away and carry the act out, which is the whole of the act the client was told of.
	pub fn carry_out(self) {
		if let Some(slot) = self.slot {
			slot.go();
		}
	}
}

impl<A: fmt::Debug> fmt::Debug for Accepted<A> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Accepted").field("act", &self.act).finish()
	}
}

/// What carries an act out once every client has been told and let go.
pub trait System: Send + Sync + 'static {
	/// Carry `act` out. Blocking, and run off the runtime's worker threads.
	fn carry_out(&self, act: Act) -> anyhow::Result<()>;
}

/// Drops every connection to the device, beneath the sessions that ran over them.
pub type Ender = Box<dyn Fn() -> BoxFuture<'static, ()> + Send + Sync>;

/// The one controller every session shares.
#[derive(Clone)]
pub struct Controller {
	inner: Arc<Inner>,
}

struct Inner {
	acts: Vec<Act>,
	system: Arc<dyn System>,
	ender: Ender,
	/// Where going away runs, so it can begin from a thread off the runtime.
	runtime: Handle,
	/// The act accepted and not yet failed, which every other asked for is refused against.
	accepted: Mutex<Option<Going>>,
	/// The act every open feed is to announce.
	going: watch::Sender<Option<Going>>,
	/// How many open feeds have not yet handed `going-away` to their link.
	untold: watch::Sender<usize>,
	/// Whether every session is to end.
	ending: watch::Sender<bool>,
	/// How many sessions are open.
	sessions: watch::Sender<usize>,
}

impl Controller {
	/// A controller offering `acts`, carried out by `system`, dropping connections with `ender`.
	///
	/// # Panics
	///
	/// Outside a Tokio runtime, whose handle going away runs on.
	pub fn new(acts: Vec<Act>, system: Arc<dyn System>, ender: Ender) -> Self {
		Self {
			inner: Arc::new(Inner {
				acts,
				system,
				ender,
				runtime: Handle::current(),
				accepted: Mutex::new(None),
				going: watch::Sender::new(None),
				untold: watch::Sender::new(0),
				ending: watch::Sender::new(false),
				sessions: watch::Sender::new(0),
			}),
		}
	}

	/// A controller offering nothing.
	///
	/// # Panics
	///
	/// Outside a Tokio runtime, as [`Controller::new`].
	pub fn none() -> Self {
		struct Nothing;
		impl System for Nothing {
			fn carry_out(&self, act: Act) -> anyhow::Result<()> {
				anyhow::bail!("this device offers no act, and was asked to {act}")
			}
		}
		Self::new(
			Vec::new(),
			Arc::new(Nothing),
			Box::new(|| Box::pin(async {})),
		)
	}

	/// Hold a session open against this controller, until the guard is dropped.
	pub fn session(&self) -> SessionGuard {
		self.inner.sessions.send_modify(|open| *open += 1);
		SessionGuard {
			inner: self.inner.clone(),
			ending: self.inner.ending.subscribe(),
		}
	}

	/// Register an open `default` feed, which is to announce the act accepted.
	pub fn feed(&self) -> Feed {
		self.inner.untold.send_modify(|untold| *untold += 1);
		Feed {
			inner: self.inner.clone(),
			going: self.inner.going.subscribe(),
			counted: true,
		}
	}

	/// Settle what to answer an `act`, logging it with the client that asked (CTL, "Going away").
	fn ask(&self, name: &str, peer: &Peer) -> Result<Accepted<Act>, CannotAct> {
		let (client, client_version) = peer.named();
		let answer = self.decide(name);
		match &answer {
			Ok(accepted) => {
				let (act, cause) = (accepted.act(), Cause::ManualControl);
				tracing::info!(%act, %cause, %client, %client_version, "act asked for and accepted");
			}
			Err(CannotAct { at, reason }) => {
				tracing::info!(act = %name, %client, %client_version, %at, %reason, "act asked for and refused");
			}
		}
		answer
	}

	fn decide(&self, name: &str) -> Result<Accepted<Act>, CannotAct> {
		let Some(act) = Act::from_name(name).filter(|act| self.inner.acts.contains(act)) else {
			return Err(CannotAct {
				at: path(&[Segment::Name("act")]),
				reason: format!("this device cannot {name}"),
			});
		};
		let slot = self
			.hold(Going {
				act: act.into(),
				cause: Cause::ManualControl,
			})
			.map_err(|already| CannotAct {
				at: path(&[]),
				reason: format!("the device is already {}", already.doing()),
			})?;
		Ok(Accepted::new(act, Some(slot)))
	}

	/// What holds the one accepted slot, where anything does.
	pub fn busy(&self) -> Option<Going> {
		*self
			.inner
			.accepted
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
	}

	/// Let go of the slot `take` took for something that was then not answered as accepted.
	fn release(&self) {
		*self
			.inner
			.accepted
			.lock()
			.unwrap_or_else(PoisonError::into_inner) = None;
	}

	/// Take the one accepted slot for `going`, held until the guard goes away or is dropped, or
	/// return what holds it.
	pub(crate) fn hold(&self, going: Going) -> Result<Slot, Going> {
		self.take(going)?;
		Ok(Slot {
			controller: self.clone(),
			going,
			held: true,
		})
	}

	/// Take the one accepted slot for `going`, or return what holds it.
	fn take(&self, going: Going) -> Result<(), Going> {
		let mut accepted = self
			.inner
			.accepted
			.lock()
			.unwrap_or_else(PoisonError::into_inner);
		if let Some(already) = *accepted {
			return Err(already);
		}
		*accepted = Some(going);
		Ok(())
	}

	/// Begin powering off for a low battery, as an accepted `power-off` is carried out, telling every
	/// open feed `low-battery` as the cause (LOW, "Shutting down").
	///
	/// `before` runs once the shutdown is certain and before any feed is told, which is where what the
	/// run on battery taught is recorded (CHG). Every act asked for from here on is refused, and nothing
	/// cancels the shutdown once begun (CTL, LOW). Returns once going away has begun, without waiting
	/// for it, and may be called from a thread off the runtime. Not begun, and `before` not run, where
	/// the device cannot power off, or where an act was accepted first, which is then the one carried
	/// out.
	pub fn low_battery(&self, before: impl FnOnce()) -> Result<(), NotBegun> {
		if !self.inner.acts.contains(&Act::PowerOff) {
			return Err(NotBegun::CannotPowerOff);
		}
		let going = Going {
			act: Act::PowerOff.into(),
			cause: Cause::LowBattery,
		};
		self.take(going).map_err(NotBegun::AlreadyGoing)?;
		tracing::info!(act = %going.act, cause = %going.cause, "act accepted");
		before();
		self.go(going);
		Ok(())
	}

	/// Go away and carry out the act of `going`, which has taken the slot and been answered.
	fn go(&self, going: Going) {
		let controller = self.clone();
		self.inner.runtime.spawn(
			async move {
				controller.going_away(going).await;
			}
			.in_current_span(),
		);
	}

	async fn going_away(&self, going: Going) {
		let Going { act, cause } = going;
		let inner = &self.inner;
		inner.going.send_replace(Some(going));
		let mut untold = inner.untold.subscribe();
		if tokio::time::timeout(TELL_TIMEOUT, untold.wait_for(|untold| *untold == 0))
			.await
			.is_err()
		{
			tracing::warn!(%act, %cause, "not every feed announced the act in time; going regardless");
		}

		inner.ending.send_replace(true);
		let mut sessions = inner.sessions.subscribe();
		if tokio::time::timeout(CLOSE_TIMEOUT, sessions.wait_for(|open| *open == 0))
			.await
			.is_err()
		{
			tracing::warn!(%act, %cause, "not every session closed in time; dropping the connections");
		}
		(inner.ender)().await;

		let Away::Power(power) = act else {
			// Bluetooth is already off by the time it goes away, so there is nothing left to carry
			// out, and the device runs on for the window a press opens next (BTC).
			tracing::info!(%act, %cause, "every connection ended; off the air");
			self.reset();
			return;
		};
		tracing::info!(%act, %cause, "carrying out the act");
		let system = inner.system.clone();
		let carried = tokio::task::spawn_blocking(move || system.carry_out(power))
			.await
			.unwrap_or_else(|err| Err(anyhow::anyhow!("the act panicked: {err}")));
		if let Err(err) = carried {
			tracing::error!(%act, %cause, err = format!("{err:#}"), "could not carry out the act");
			// Nothing is left connected to be told, and the next client may ask again.
			self.reset();
		}
	}

	/// Be ready for the next act, once nothing is left connected from going away.
	fn reset(&self) {
		let inner = &self.inner;
		inner.going.send_replace(None);
		inner.ending.send_replace(false);
		self.release();
	}
}

/// The one accepted slot, taken for an act and held until the act goes away or is let go.
///
/// Dropping the slot without [`Slot::go`] lets it go again, so an act that was taken and then not
/// answered as accepted never strands the slot and leaves every later act refused.
#[must_use = "dropping the slot lets it go again without going away"]
pub(crate) struct Slot {
	controller: Controller,
	going: Going,
	held: bool,
}

impl Slot {
	/// Go away and carry the act out, which lets the slot go once it is done.
	pub(crate) fn go(mut self) {
		self.held = false;
		self.controller.go(self.going);
	}
}

impl Drop for Slot {
	fn drop(&mut self) {
		if self.held {
			self.controller.release();
		}
	}
}

/// A session held open against the controller, which ends when every session is to.
pub struct SessionGuard {
	inner: Arc<Inner>,
	ending: watch::Receiver<bool>,
}

impl SessionGuard {
	/// Resolve once every session is to end.
	pub async fn ending(&mut self) {
		if self.ending.wait_for(|ending| *ending).await.is_err() {
			std::future::pending::<()>().await;
		}
	}
}

impl Drop for SessionGuard {
	fn drop(&mut self) {
		self.inner.sessions.send_modify(|open| *open -= 1);
	}
}

/// An open `default` feed, counted until it has announced the act accepted or has closed.
pub struct Feed {
	inner: Arc<Inner>,
	going: watch::Receiver<Option<Going>>,
	counted: bool,
}

impl Feed {
	/// Resolve with the act to announce and its cause, once one has been accepted. Cancel-safe.
	pub async fn going(&mut self) -> Going {
		loop {
			if let Some(going) = *self.going.borrow_and_update() {
				return going;
			}
			if self.going.changed().await.is_err() {
				std::future::pending::<()>().await;
			}
		}
	}

	/// Record that this feed has handed `going-away` to its link.
	pub fn told(&mut self) {
		if std::mem::take(&mut self.counted) {
			self.inner.untold.send_modify(|untold| *untold -= 1);
		}
	}
}

impl Drop for Feed {
	fn drop(&mut self) {
		self.told();
	}
}

/// Serve a power stream a client opened with `power`, until it ends (CTL, "The exchange").
pub async fn serve<S>(
	stream: &mut S,
	controller: &Controller,
	peer: &Peer,
) -> Result<(), SessionError>
where
	S: AsyncRead + AsyncWrite + Unpin,
{
	let acts = controller
		.inner
		.acts
		.iter()
		.map(|act| act.name().to_owned())
		.collect();
	send(stream, &Message::Acts { acts }).await?;

	loop {
		let raw = match read_message(stream).await {
			Ok(Some(raw)) => raw,
			Ok(None) => return Ok(()),
			Err(err) => return Err(SessionError::Fault(err.to_string())),
		};
		match read::<Message>(&raw) {
			Ok(Reading::Message(Message::Act { act })) => match controller.ask(&act, peer) {
				Ok(accepted) => {
					let answer = answer(stream, &Message::Accepted).await;
					accepted.carry_out();
					answer?;
				}
				Err(CannotAct { at, reason }) => {
					let refusal = Message::CannotAct {
						act: act.clone(),
						at,
						reason,
					};
					send(stream, &refusal).await?;
				}
			},
			Ok(Reading::Message(Message::Hello { name, version })) => {
				tracing::info!(client = %name, client_version = %version, "client named itself");
			}
			Ok(Reading::Message(_)) => {
				// Nothing a power stream does anything about, which MSG makes a no-op.
				tracing::debug!("a message the power stream has nothing to do about");
			}
			Ok(Reading::Skipped(skip)) => tracing::debug!(%skip, "message passed over"),
			Ok(Reading::Refused(refusal)) => tracing::warn!(%refusal, "message refused"),
			Err(fault) => {
				tracing::warn!(%fault, "protocol fault; closing the stream");
				return Err(SessionError::Fault(fault.to_string()));
			}
		}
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

/// Hand an acceptance to the link, giving up after [`ANSWER_TIMEOUT`]. The write is flow-controlled
/// down to the peer, so a peer that stops reading would otherwise leave it pending for as long as it
/// holds the link, and the act it has already accepted never carried out.
pub(crate) async fn answer<S: AsyncWrite + Unpin>(
	stream: &mut S,
	message: &Message,
) -> Result<(), SessionError> {
	match tokio::time::timeout(ANSWER_TIMEOUT, send(stream, message)).await {
		Ok(written) => written,
		Err(_) => Err(SessionError::Stream(
			"the peer did not read the acceptance".to_owned(),
		)),
	}
}

#[cfg(test)]
mod tests;
