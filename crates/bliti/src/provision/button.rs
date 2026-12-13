//! The USER button: one event for each press (PRV, "Going on the air").

use std::{io, thread, time::Duration};

use async_trait::async_trait;
use tokio::sync::{mpsc, watch};

use crate::{facts::case, gpio};

/// The line the USER button is on, by the name the kernel gives it on the pin header.
const USER_LINE: &str = "GPIO27";

/// How often the line is read, where it is polled.
const POLL: Duration = Duration::from_millis(20);

/// How long the line must hold its new level before the kernel reports an edge, so contact bounce
/// is not a press and a held button is not many.
const DEBOUNCE: Duration = Duration::from_millis(60);

/// How long to wait before asking for the line again, where watching it failed.
const RETRY: Duration = Duration::from_secs(10);

/// How many reads in a row must agree before the line is taken to have changed, so contact bounce
/// is not a press and a held button is not many.
const STABLE: u32 = 3;

/// An input that is pressed.
#[async_trait]
pub trait Button: Send {
	/// Resolve when the button is next pressed. A button held down is one press, however long.
	async fn pressed(&mut self);
}

/// One line the button's level can be read from.
#[async_trait]
pub trait Line: Send {
	/// Whether the line is high.
	async fn is_high(&mut self) -> io::Result<bool>;
}

/// A line read by the name the kernel gives it, off the async runtime.
#[derive(Clone)]
pub struct Named(&'static str);

impl Named {
	pub const fn new(name: &'static str) -> Self {
		Self(name)
	}
}

#[async_trait]
impl Line for Named {
	async fn is_high(&mut self) -> io::Result<bool> {
		let name = self.0;
		tokio::task::spawn_blocking(move || gpio::read_by_name(name))
			.await
			.map_err(io::Error::other)?
	}
}

/// The USER button of the board, read at intervals, for provisioning, which is short-lived.
pub fn user() -> Polled<Named> {
	Polled::new(Named(USER_LINE))
}

/// The USER button of the board, watched for edges, for the daemon, which watches it for as long
/// as it runs. The kernel debounces the line and wakes nothing until it moves.
pub fn watched_user() -> Watched {
	Watched::watching(|| gpio::Edges::request(USER_LINE, DEBOUNCE), RETRY)
}

/// One line reporting each edge, the kernel debouncing it.
pub trait Edged: Send {
	/// Whether the line is high after the next edge. Blocking.
	fn next_edge(&mut self) -> io::Result<bool>;
}

impl Edged for gpio::Edges {
	fn next_edge(&mut self) -> io::Result<bool> {
		self.next()
	}
}

/// A button watched on a thread of its own, which wakes only when the line moves.
pub struct Watched(mpsc::UnboundedReceiver<()>);

impl Watched {
	/// Watch the button on the line `open` gives, asking for the line again `retry` later wherever
	/// opening or reading it fails, for as long as anything holds the button.
	fn watching<E: Edged + 'static>(
		mut open: impl FnMut() -> io::Result<E> + Send + 'static,
		retry: Duration,
	) -> Self {
		let (presses, pressed) = mpsc::unbounded_channel();
		let watch = move || {
			loop {
				match open() {
					Ok(mut line) => {
						loop {
							match line.next_edge() {
								// The line is pulled up and goes low while the button is held, and
								// the kernel has settled the bounce, so each fall is one press.
								Ok(false) => {
									if presses.send(()).is_err() {
										return;
									}
								}
								Ok(true) => {}
								Err(err) => {
									tracing::warn!(%err, "cannot read the USER button; asking for the line again");
									break;
								}
							}
						}
					}
					// A line that cannot be watched is retried for as long as the daemon runs, since
					// a device that cannot be put on the air is unreachable.
					Err(err) => tracing::warn!(%err, "cannot watch the USER button; retrying"),
				}
				thread::sleep(retry);
			}
		};
		if let Err(err) = thread::Builder::new()
			.name("user-button".to_owned())
			.spawn(watch)
		{
			tracing::error!(%err, "cannot watch the USER button; it will not be read");
		}
		Self(pressed)
	}
}

#[async_trait]
impl Button for Watched {
	async fn pressed(&mut self) {
		match self.0.recv().await {
			Some(()) => {}
			// Nothing watches the line any more, and nothing will press it again.
			None => std::future::pending().await,
		}
	}
}

/// The case switch, on the line the case watch reads, which reads low while the switch is held down.
pub fn case_switch() -> Named {
	Named::new(case::LINE)
}

/// Wait until `line`, which reads low while held, has been found held and then let go. Takes contact
/// bounce for neither, and a line that is held as the wait begins counts as held. Fails where the line
/// cannot be read (PHW, "The case switch").
// spec: PHW
pub async fn pressed_and_released<L: Line>(line: &mut L) -> io::Result<()> {
	let mut debounce = Debounce::released();
	let mut held = false;
	loop {
		tokio::time::sleep(POLL).await;
		match debounce.settle(!line.is_high().await?) {
			Some(true) => held = true,
			Some(false) if held => return Ok(()),
			_ => {}
		}
	}
}

/// A button that notes it has been pressed, for the steps to ask about.
pub struct Recorded<B> {
	button: B,
	seen: watch::Sender<bool>,
}

/// Whether the USER button has been pressed since the daemon started (PHW, "The USER button").
#[derive(Clone)]
pub struct Seen(watch::Receiver<bool>);

/// A button that notes each press, and the record of it.
pub fn record<B: Button>(button: B) -> (Recorded<B>, Seen) {
	let (seen, record) = watch::channel(false);
	(Recorded { button, seen }, Seen(record))
}

impl Seen {
	/// Whether a press has been seen.
	pub fn pressed(&self) -> bool {
		*self.0.borrow()
	}

	/// Resolve once a press has been seen.
	pub async fn wait(&mut self) {
		if self.0.wait_for(|seen| *seen).await.is_err() {
			// The daemon is stopping.
			std::future::pending::<()>().await;
		}
	}
}

#[async_trait]
impl<B: Button> Button for Recorded<B> {
	async fn pressed(&mut self) {
		self.button.pressed().await;
		self.seen.send_replace(true);
	}
}

/// A button found by reading its line at intervals, which reads low while the button is held.
pub struct Polled<L> {
	line: L,
	debounce: Debounce,
	failing: bool,
}

impl<L: Line> Polled<L> {
	pub fn new(line: L) -> Self {
		Self {
			line,
			debounce: Debounce::new(),
			failing: false,
		}
	}
}

#[async_trait]
impl<L: Line> Button for Polled<L> {
	async fn pressed(&mut self) {
		loop {
			tokio::time::sleep(POLL).await;
			match self.line.is_high().await {
				Ok(high) => {
					if self.failing {
						tracing::info!("reading the USER button again");
						self.failing = false;
					}
					if self.debounce.sample(!high) {
						return;
					}
				}
				// A line that cannot be read is retried for as long as the daemon runs, since a device
				// that cannot be put on the air is unreachable. Said once per failure, not on every read.
				Err(err) => {
					if !self.failing {
						tracing::warn!(%err, "cannot read the USER button; retrying");
						self.failing = true;
					}
				}
			}
		}
	}
}

/// Settles a stream of reads into presses.
struct Debounce {
	/// What the line has settled at: held, or not.
	held: bool,
	/// How many reads in a row have disagreed with that.
	disagreeing: u32,
}

impl Debounce {
	/// Starts out taking the button as held, so one that is down as the daemon starts is not a press:
	/// it counts once it has been let go and pressed again.
	fn new() -> Self {
		Self {
			held: true,
			disagreeing: 0,
		}
	}

	/// Starts out taking the button as let go, so one that is down as the wait begins is a press.
	fn released() -> Self {
		Self {
			held: false,
			disagreeing: 0,
		}
	}

	/// Take a read, `true` if the button was found held, and say whether it makes a new press.
	fn sample(&mut self, held: bool) -> bool {
		self.settle(held) == Some(true)
	}

	/// Take a read, `true` if the button was found held, and say what it has settled at where that has
	/// changed: a press, or a release.
	fn settle(&mut self, held: bool) -> Option<bool> {
		if held == self.held {
			self.disagreeing = 0;
			return None;
		}
		self.disagreeing += 1;
		if self.disagreeing < STABLE {
			return None;
		}
		self.held = held;
		self.disagreeing = 0;
		Some(held)
	}
}

/// A button pressed from a test.
#[cfg(test)]
pub struct Fake(tokio::sync::mpsc::UnboundedReceiver<()>);

#[cfg(test)]
impl Fake {
	/// A button, and what presses it.
	pub fn new() -> (Self, Presser) {
		let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
		(Self(rx), Presser(tx))
	}
}

/// Presses a [`Fake`].
#[cfg(test)]
#[derive(Clone)]
pub struct Presser(tokio::sync::mpsc::UnboundedSender<()>);

#[cfg(test)]
impl Presser {
	pub fn press(&self) {
		let _ = self.0.send(());
	}
}

#[cfg(test)]
#[async_trait]
impl Button for Fake {
	async fn pressed(&mut self) {
		match self.0.recv().await {
			Some(()) => {}
			None => std::future::pending().await,
		}
	}
}

#[cfg(test)]
mod tests {
	use std::{
		collections::VecDeque,
		sync::{Arc, Mutex},
	};

	use super::*;

	/// The edges it is given, and then nothing ever again.
	#[derive(Clone)]
	struct Edges(Arc<Mutex<VecDeque<io::Result<bool>>>>);

	impl Edges {
		fn new(edges: impl IntoIterator<Item = io::Result<bool>>) -> Self {
			Self(Arc::new(Mutex::new(edges.into_iter().collect())))
		}
	}

	impl Edged for Edges {
		fn next_edge(&mut self) -> io::Result<bool> {
			match self.0.lock().unwrap().pop_front() {
				Some(edge) => edge,
				// A real line blocks until it moves, and this one never does again.
				None => loop {
					thread::park();
				},
			}
		}
	}

	/// How long the watcher waits before asking for the line again, kept short for the tests.
	const SOON: Duration = Duration::from_millis(10);

	/// Each fall of the line is one press, and a rise is none.
	#[tokio::test]
	async fn each_fall_of_the_line_is_one_press() {
		let edges = Edges::new([Ok(false), Ok(true), Ok(false)]);
		let mut button = Watched::watching(move || Ok(edges.clone()), SOON);
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.expect("the first press");
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.expect("the second press, the rise between them being none");
		assert!(
			tokio::time::timeout(Duration::from_millis(100), button.pressed())
				.await
				.is_err(),
			"a line that has stopped moving is not a press"
		);
	}

	/// A line that cannot be read, and one that cannot be asked for, are asked for again.
	#[tokio::test]
	async fn a_line_that_cannot_be_watched_is_asked_for_again() {
		let edges = Edges::new([Err(io::Error::other("the line went away")), Ok(false)]);
		let mut opens = 0;
		let mut button = Watched::watching(
			move || {
				opens += 1;
				if opens == 1 {
					return Err(io::Error::other("the line is busy"));
				}
				Ok(edges.clone())
			},
			SOON,
		);
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.expect("a press once the line could be watched again");
	}

	/// A line that reads what it is given, and then stays high.
	struct Script(Arc<Mutex<VecDeque<io::Result<bool>>>>);

	impl Script {
		fn new(reads: impl IntoIterator<Item = io::Result<bool>>) -> Self {
			Self(Arc::new(Mutex::new(reads.into_iter().collect())))
		}
	}

	#[async_trait]
	impl Line for Script {
		async fn is_high(&mut self) -> io::Result<bool> {
			self.0.lock().unwrap().pop_front().unwrap_or(Ok(true))
		}
	}

	fn low(count: usize) -> impl Iterator<Item = io::Result<bool>> {
		std::iter::repeat_with(|| Ok(false)).take(count)
	}

	fn high(count: usize) -> impl Iterator<Item = io::Result<bool>> {
		std::iter::repeat_with(|| Ok(true)).take(count)
	}

	/// How long a read takes to be found pending, which the paused clock reaches by auto-advance.
	async fn is_pending(button: &mut Polled<Script>) -> bool {
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.is_err()
	}

	#[tokio::test(start_paused = true)]
	async fn a_press_is_found_once_the_line_has_stayed_low() {
		let line = Script::new(high(5).chain(low(STABLE as usize)));
		let mut button = Polled::new(line);
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.expect("pressed");
	}

	#[tokio::test(start_paused = true)]
	async fn a_press_held_down_is_one_press() {
		let line = Script::new(high(5).chain(low(200)));
		let mut button = Polled::new(line);
		button.pressed().await;
		assert!(is_pending(&mut button).await, "a held button pressed again");
	}

	#[tokio::test(start_paused = true)]
	async fn a_press_after_a_release_is_another() {
		let line = Script::new(high(5).chain(low(10)).chain(high(10)).chain(low(10)));
		let mut button = Polled::new(line);
		button.pressed().await;
		button.pressed().await;
	}

	#[tokio::test(start_paused = true)]
	async fn bounce_is_not_a_press() {
		let bounce = (0..20).flat_map(|_| low(STABLE as usize - 1).chain(high(1)));
		let line = Script::new(high(5).chain(bounce));
		let mut button = Polled::new(line);
		assert!(is_pending(&mut button).await, "contact bounce was a press");
	}

	#[tokio::test(start_paused = true)]
	async fn bounce_on_release_is_not_a_second_press() {
		let bounce = (0..20).flat_map(|_| high(STABLE as usize - 1).chain(low(1)));
		let line = Script::new(high(5).chain(low(10)).chain(bounce));
		let mut button = Polled::new(line);
		button.pressed().await;
		assert!(
			is_pending(&mut button).await,
			"bounce on release was a press"
		);
	}

	#[tokio::test(start_paused = true)]
	async fn a_button_held_as_the_daemon_starts_is_not_a_press() {
		let line = Script::new(low(50).chain(high(10)));
		let mut button = Polled::new(line);
		assert!(is_pending(&mut button).await);
	}

	#[tokio::test(start_paused = true)]
	async fn a_line_that_cannot_be_read_is_retried() {
		let failure = || Err(io::Error::other("no such line"));
		let line = Script::new(
			high(5)
				.chain([failure(), failure(), failure()])
				.chain(low(STABLE as usize)),
		);
		let mut button = Polled::new(line);
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.expect("pressed once the line could be read again");
	}

	#[tokio::test(start_paused = true)]
	async fn a_failed_read_does_not_break_a_run_of_agreeing_reads() {
		let line = Script::new(
			high(5)
				.chain(low(STABLE as usize - 1))
				.chain([Err(io::Error::other("busy"))])
				.chain(low(1)),
		);
		let mut button = Polled::new(line);
		tokio::time::timeout(Duration::from_secs(1), button.pressed())
			.await
			.expect("pressed");
	}

	async fn lever_is_pending(line: Script) -> bool {
		let mut line = line;
		tokio::time::timeout(Duration::from_secs(1), pressed_and_released(&mut line))
			.await
			.is_err()
	}

	// spec: PHW
	#[tokio::test(start_paused = true)]
	async fn a_lever_pressed_and_let_go_is_found() {
		let mut line = Script::new(high(5).chain(low(10)).chain(high(10)));
		tokio::time::timeout(Duration::from_secs(1), pressed_and_released(&mut line))
			.await
			.expect("found")
			.expect("read");
	}

	// spec: PHW
	#[tokio::test(start_paused = true)]
	async fn a_lever_that_is_only_pressed_is_not_yet_let_go() {
		assert!(lever_is_pending(Script::new(high(5).chain(low(200)))).await);
	}

	// spec: PHW
	#[tokio::test(start_paused = true)]
	async fn a_lever_left_up_is_not_pressed() {
		assert!(lever_is_pending(Script::new(high(200))).await);
	}

	// spec: PHW
	#[tokio::test(start_paused = true)]
	async fn bounce_is_neither_a_press_nor_a_release_of_the_lever() {
		let bounce = (0..20).flat_map(|_| low(STABLE as usize - 1).chain(high(1)));
		assert!(lever_is_pending(Script::new(high(5).chain(bounce))).await);

		let bounce = (0..20).flat_map(|_| high(STABLE as usize - 1).chain(low(1)));
		assert!(lever_is_pending(Script::new(high(5).chain(low(10)).chain(bounce))).await);
	}

	/// A case switch that is held down as the wait begins is a press, as it is with the case closed.
	// spec: PHW
	#[tokio::test(start_paused = true)]
	async fn a_lever_held_as_the_wait_begins_counts_as_pressed() {
		let mut line = Script::new(low(10).chain(high(10)));
		tokio::time::timeout(Duration::from_secs(1), pressed_and_released(&mut line))
			.await
			.expect("found")
			.expect("read");
	}

	// spec: PHW
	#[tokio::test(start_paused = true)]
	async fn a_lever_that_cannot_be_read_fails() {
		let mut line = Script::new([Err(io::Error::other("no such line"))]);
		let err = pressed_and_released(&mut line).await.unwrap_err();
		assert_eq!(err.to_string(), "no such line");
	}

	// spec: PHW
	#[tokio::test]
	async fn a_recorded_button_notes_its_press() {
		let (button, presser) = Fake::new();
		let (mut button, mut seen) = record(button);
		assert!(!seen.pressed());
		presser.press();
		button.pressed().await;
		assert!(seen.pressed());
		tokio::time::timeout(Duration::from_secs(1), seen.wait())
			.await
			.expect("already seen");
	}

	#[tokio::test]
	async fn a_press_is_waited_for() {
		let (button, presser) = Fake::new();
		let (mut button, seen) = record(button);
		let mut waiting = seen.clone();
		let wait = tokio::spawn(async move { waiting.wait().await });
		tokio::task::yield_now().await;
		assert!(!wait.is_finished());
		presser.press();
		button.pressed().await;
		wait.await.unwrap();
	}

	#[tokio::test]
	async fn the_fake_presses_when_told() {
		let (mut button, presser) = Fake::new();
		presser.press();
		button.pressed().await;
	}
}
