//! The USER button, and the case-switch lever, as the daemon and provisioning read them.
//!
//! The USER button is one event for each press, watched for edges (BTC, "The window"; PRV, "Going
//! on the air"). The lever is read by level, since what it needs to know is that it was held and
//! then let go (PHW, "The case switch").

use std::{io, thread, time::Duration};

use async_trait::async_trait;
use tokio::sync::{mpsc, watch};

use crate::{facts::case, gpio};

/// The line the USER button is on, by the name the kernel gives it on the pin header.
const USER_LINE: &str = "GPIO27";

/// How often the lever's line is read.
const POLL: Duration = Duration::from_millis(20);

/// How long the line must hold its new level before the kernel reports an edge, so contact bounce
/// is not a press and a held button is not many.
const DEBOUNCE: Duration = Duration::from_millis(60);

/// How long to wait before asking for the line again, or before trying to start the watcher again,
/// the first time either failed.
const RETRY: Duration = Duration::from_secs(10);

/// How many times longer than the first wait the wait between attempts may grow, so a line that is
/// never coming back costs a wakeup every few minutes rather than one every ten seconds for the
/// life of the daemon.
const BACKOFF: u32 = 64;

/// How many failures in a row are worth a log line each, before the rest are logged at debug: by
/// then the line is plainly not coming back, and a line every wait only fills the journal.
const LOUD: u32 = 3;

/// How many reads in a row must agree before the lever's line is taken to have changed, so contact
/// bounce is not a press and a held lever is not many.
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

/// The USER button of the board, watched for edges by the kernel, which debounces the line and
/// wakes nothing until it moves.
pub fn user() -> Watched {
	Watched::watching(|| gpio::Edges::request(USER_LINE, DEBOUNCE), RETRY)
}

/// One line reporting each edge, the kernel debouncing it.
pub trait Edged: Send {
	/// Whether the line is high after the next edge. Blocks until it moves.
	fn next_edge(&mut self) -> io::Result<bool>;
}

impl Edged for gpio::Edges {
	fn next_edge(&mut self) -> io::Result<bool> {
		self.next()
	}
}

/// Starts the thread that watches the line, or says why it could not.
type Start = Box<dyn FnMut() -> io::Result<()> + Send>;

/// How long to wait between attempts at something that keeps failing, doubling with each failure
/// in a row up to [`BACKOFF`] times the first wait, and back to the first wait once one works.
///
/// Retrying never gives up: a device whose USER button is never read cannot be put on the air, and
/// is unreachable. It is the cadence that backs off, and the logging with it.
struct Retry {
	first: Duration,
	wait: Duration,
	failures: u32,
}

impl Retry {
	const fn new(first: Duration) -> Self {
		Self {
			first,
			wait: first,
			failures: 0,
		}
	}

	/// Note a failure: how long to wait before trying again, and whether it is one of the first
	/// [`LOUD`], which are logged at full rate.
	fn failed(&mut self) -> (Duration, bool) {
		let wait = self.wait;
		self.failures += 1;
		self.wait = (self.wait * 2).min(self.first * BACKOFF);
		(wait, self.failures <= LOUD)
	}

	/// Back to the first wait, once something worked.
	fn worked(&mut self) {
		self.wait = self.first;
		self.failures = 0;
	}
}

/// A button watched on a thread of its own, which blocks on the line and wakes only when it moves.
///
/// The thread is started by the first [`Button::pressed`], and lives until the process exits: it
/// notices a dropped receiver only on its next send, and is otherwise blocked in [`Edged`]. That
/// suits both consumers, which hold the button for as long as they run.
pub struct Watched {
	presses: mpsc::UnboundedReceiver<()>,
	/// Until the thread is running.
	start: Option<Start>,
	retry: Retry,
}

impl Watched {
	/// Watch the button on the line `open` gives, asking for the line again `retry` later wherever
	/// opening or reading it fails.
	fn watching<E: Edged + 'static>(
		open: impl Fn() -> io::Result<E> + Clone + Send + 'static,
		retry: Duration,
	) -> Self {
		let (presses, pressed) = mpsc::unbounded_channel();
		let start = move || {
			let (open, presses) = (open.clone(), presses.clone());
			thread::Builder::new()
				.name("user-button".to_owned())
				.spawn(move || watch(&open, &presses, retry))
				.map(drop)
		};
		Self {
			presses: pressed,
			start: Some(Box::new(start)),
			retry: Retry::new(retry),
		}
	}
}

/// Report each press on `presses` until nothing reads them, asking for the line again `first` later
/// wherever opening or reading it fails, and later still while it keeps failing. Blocking.
fn watch<E: Edged>(
	open: &impl Fn() -> io::Result<E>,
	presses: &mpsc::UnboundedSender<()>,
	first: Duration,
) {
	let mut retry = Retry::new(first);
	loop {
		let wait = match open() {
			Ok(mut line) => {
				retry.worked();
				loop {
					match line.next_edge() {
						// The line is pulled up and goes low while the button is held, and the
						// kernel has settled the bounce, so each fall is one press.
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
				first
			}
			// A line that cannot be watched is retried for as long as the daemon runs, since a
			// device that cannot be put on the air is unreachable. Only the cadence backs off.
			Err(err) => {
				let (wait, loud) = retry.failed();
				if loud {
					tracing::warn!(%err, ?wait, "cannot watch the USER button; retrying");
				} else {
					tracing::debug!(%err, ?wait, "cannot watch the USER button; retrying");
				}
				wait
			}
		};
		thread::sleep(wait);
	}
}

#[async_trait]
impl Button for Watched {
	async fn pressed(&mut self) {
		// A thread that cannot be started is retried on the same cadence as a line that cannot be
		// watched, since a button that is never read leaves the device unreachable for good.
		while let Some(start) = &mut self.start {
			match start() {
				Ok(()) => {
					self.retry.worked();
					self.start = None;
				}
				Err(err) => {
					let (wait, loud) = self.retry.failed();
					if loud {
						tracing::error!(%err, ?wait, "cannot start watching the USER button; retrying");
					} else {
						tracing::debug!(%err, ?wait, "cannot start watching the USER button; retrying");
					}
					tokio::time::sleep(wait).await;
				}
			}
		}
		match self.presses.recv().await {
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

/// Settles a stream of reads of the lever's line into presses and releases.
struct Debounce {
	/// What the line has settled at: held, or not.
	held: bool,
	/// How many reads in a row have disagreed with that.
	disagreeing: u32,
}

impl Debounce {
	/// Starts out taking the lever as let go, so one that is down as the wait begins is a press.
	fn released() -> Self {
		Self {
			held: false,
			disagreeing: 0,
		}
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
		sync::{
			Arc, Mutex,
			atomic::{AtomicUsize, Ordering},
		},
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
		let opens = Arc::new(AtomicUsize::new(0));
		let mut button = Watched::watching(
			move || {
				if opens.fetch_add(1, Ordering::SeqCst) == 0 {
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

	/// A button held down as the daemon starts is not a press: the line is already low, and only the
	/// fall after it has been let go is one.
	#[tokio::test]
	async fn a_button_held_as_the_daemon_starts_is_not_a_press() {
		let edges = Edges::new([Ok(true)]);
		let mut button = Watched::watching(move || Ok(edges.clone()), SOON);
		assert!(
			tokio::time::timeout(Duration::from_millis(100), button.pressed())
				.await
				.is_err(),
			"letting a held button go was a press"
		);
	}

	/// A watcher thread that cannot be started is tried again, rather than leaving the button unread
	/// and the device unreachable for the daemon's life.
	#[tokio::test]
	async fn a_watcher_that_cannot_be_started_is_started_again() {
		let edges = Edges::new([Ok(false)]);
		let (presses, pressed) = mpsc::unbounded_channel();
		let starts = Arc::new(AtomicUsize::new(0));
		let (counting, line) = (starts.clone(), edges.clone());
		let start = move || {
			if counting.fetch_add(1, Ordering::SeqCst) < 2 {
				return Err(io::Error::other("cannot spawn a thread"));
			}
			let (line, presses) = (line.clone(), presses.clone());
			thread::Builder::new()
				.spawn(move || watch(&move || Ok(line.clone()), &presses, SOON))
				.map(drop)
		};
		let mut button = Watched {
			presses: pressed,
			start: Some(Box::new(start)),
			retry: Retry::new(SOON),
		};
		tokio::time::timeout(Duration::from_secs(5), button.pressed())
			.await
			.expect("a press once the watcher could be started");
		assert_eq!(starts.load(Ordering::SeqCst), 3, "two failures and a start");
	}

	/// A line that keeps failing is asked for on a lengthening cadence rather than the first one for
	/// ever, only the first few failures are worth a log line each, and anything that works starts
	/// the cadence over.
	#[test]
	fn retrying_backs_off_and_quietens_while_it_keeps_failing() {
		let first = Duration::from_secs(10);
		let mut retry = Retry::new(first);
		assert_eq!(retry.failed(), (first, true));
		assert_eq!(retry.failed(), (first * 2, true));
		assert_eq!(retry.failed(), (first * 4, true));
		assert_eq!(
			retry.failed(),
			(first * 8, false),
			"the fourth failure in a row and every one after it is logged at debug"
		);

		let waits: Vec<Duration> = (0..20).map(|_| retry.failed().0).collect();
		assert!(
			waits.iter().all(|wait| *wait <= first * BACKOFF),
			"the wait grows no further than the ceiling: {waits:?}"
		);
		assert_eq!(waits.last(), Some(&(first * BACKOFF)));

		retry.worked();
		assert_eq!(
			retry.failed(),
			(first, true),
			"a line that came back and went again is asked for promptly"
		);
	}

	/// A watcher that can never be started is tried for as long as the daemon runs, but on a
	/// lengthening cadence, so a device whose line is simply not there does not wake and log every
	/// ten seconds for ever.
	#[tokio::test(start_paused = true)]
	async fn a_watcher_that_can_never_be_started_backs_off() {
		let first = Duration::from_secs(10);
		let attempts = Arc::new(Mutex::new(Vec::new()));
		let seen = attempts.clone();
		let start = move || {
			seen.lock().unwrap().push(tokio::time::Instant::now());
			Err(io::Error::other("cannot spawn a thread"))
		};
		let (_presses, pressed) = mpsc::unbounded_channel();
		let mut button = Watched {
			presses: pressed,
			start: Some(Box::new(start)),
			retry: Retry::new(first),
		};
		// Never a press, since the watcher never starts; what an hour of trying costs is the point.
		let hour = Duration::from_secs(60 * 60);
		assert!(tokio::time::timeout(hour, button.pressed()).await.is_err());

		let attempts = attempts.lock().unwrap().clone();
		let gaps: Vec<Duration> = attempts.windows(2).map(|pair| pair[1] - pair[0]).collect();
		assert_eq!(
			gaps.get(..4),
			Some(&[first, first * 2, first * 4, first * 8][..]),
			"the wait doubles with each failure in a row"
		);
		assert!(
			gaps.iter().all(|gap| *gap <= first * BACKOFF),
			"the wait grows no further than the ceiling: {gaps:?}"
		);
		assert!(
			attempts.len() < 20,
			"an hour of retrying took {} attempts, where the first cadence alone would take 360",
			attempts.len()
		);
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
