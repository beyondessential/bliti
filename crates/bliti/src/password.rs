//! The control password: whether control is protected, and unlocking a channel with the password of
//! the control account.
//!
//! Behaviour is specified in `.workhorse/specs/control/password.md` (CPW). One [`Gate`] is held
//! device-wide and decides, each time it is asked, whether control is protected, open or failed. Each
//! channel holds a [`Lock`] over it, which an `unlock` the operating system accepts holds unlocked
//! until the channel ends.

use std::sync::Arc;

use bliti_core::channel::{
	envelope::{Reading, read},
	messages::{Message, Secret},
	readings::Entry,
	stream::{read_message, write_message},
};
use futures::{AsyncRead, AsyncWrite};
use tokio::sync::watch;

use crate::session::{Peer, SessionError};

mod account;
#[cfg(all(target_os = "linux", feature = "pam"))]
mod pam;
#[cfg(test)]
mod tests;

/// The fact a device reports its decision as (NFO).
const FACT: &str = "control-protection";

/// Whether control is protected, decided now (CPW, "Protected, open and failed").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Protection {
	/// The control account, by name, has a usable password.
	Protected(String),
	/// Nothing to check against: every channel is unlocked.
	Open,
	/// The device cannot tell, and no channel is unlocked. Carries why.
	Failed(String),
}

/// What the operating system made of a password.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
	not(any(test, all(target_os = "linux", feature = "pam"))),
	expect(
		dead_code,
		reason = "only a build that checks passwords accepts or rejects one"
	)
)]
pub enum Verdict {
	/// The password is the control account's, and the account may be used.
	Accepted,
	/// The operating system refused it, for the reason given.
	Rejected(String),
	/// The check itself failed, for the reason given.
	Failed(String),
}

/// What decides whether control is protected, and checks a password.
pub trait Authority: Send + Sync + 'static {
	/// Whether control is protected, open or failed, decided now.
	fn protection(&self) -> Protection;

	/// Check `password` against `account`. Blocking, and run off the runtime's worker threads.
	fn check(&self, account: &str, password: &str) -> Verdict;
}

/// The one gate every channel shares.
#[derive(Clone)]
pub struct Gate(Arc<dyn Authority>);

impl Gate {
	pub fn new(authority: impl Authority) -> Self {
		Self(Arc::new(authority))
	}

	/// The operating system's own accounts, with `account` as the control account, or the first
	/// regular account where none is named.
	pub fn system(account: Option<String>) -> Self {
		Self::new(account::System::new(account))
	}

	/// A gate under which control is always open, for tests that are not about it.
	#[cfg(test)]
	pub fn open() -> Self {
		struct Open;
		impl Authority for Open {
			fn protection(&self) -> Protection {
				Protection::Open
			}
			fn check(&self, _: &str, _: &str) -> Verdict {
				Verdict::Accepted
			}
		}
		Self::new(Open)
	}

	/// A gate whose protection and password a test sets, and the handle that sets them.
	#[cfg(test)]
	pub fn fake(protection: Protection, password: &str) -> (Self, Arc<Fake>) {
		let fake = Arc::new(Fake {
			protection: std::sync::Mutex::new(protection),
			password: std::sync::Mutex::new(password.to_owned()),
		});
		(Self(fake.clone()), fake)
	}

	pub fn protection(&self) -> Protection {
		self.0.protection()
	}

	/// The decision as the `control-protection` fact (NFO).
	pub fn fact(&self, at: u64) -> Entry {
		match self.protection() {
			Protection::Protected(_) => Entry::text(at, FACT, "password"),
			Protection::Open => Entry::text(at, FACT, "open"),
			Protection::Failed(reason) => Entry::broken(at, FACT, "text", reason),
		}
	}

	/// A new channel's lock, not unlocked.
	pub fn lock(&self) -> Lock {
		Lock {
			gate: self.clone(),
			unlocked: Arc::new(watch::Sender::new(false)),
		}
	}
}

/// One channel's lock, shared by every stream on it.
#[derive(Clone)]
pub struct Lock {
	gate: Gate,
	/// Set by an `unlock` accepted while control was protected, and never cleared (CPW).
	unlocked: Arc<watch::Sender<bool>>,
}

impl Lock {
	/// Whether the channel is unlocked now: always where control is open, never where it has failed,
	/// and otherwise where the password was accepted on it.
	pub fn unlocked(&self) -> bool {
		match self.gate.protection() {
			Protection::Open => true,
			Protection::Failed(_) => false,
			Protection::Protected(_) => *self.unlocked.borrow(),
		}
	}

	/// Resolves each time the password is accepted on this channel, for the first time.
	pub fn watch(&self) -> watch::Receiver<bool> {
		self.unlocked.subscribe()
	}

	/// Answer one `unlock`, logging it with the client that asked (CPW, "Unlocking a channel").
	pub async fn unlock(&self, password: Secret, peer: &Peer) -> Message {
		let (client, client_version) = peer.named();
		match self.gate.protection() {
			Protection::Open => {
				tracing::info!(%client, %client_version, "unlock while control is open; answered unlocked");
				Message::Unlocked
			}
			Protection::Failed(reason) => {
				tracing::warn!(%client, %client_version, %reason, "unlock while control has failed; refused");
				refused(
					"$",
					format!("the device cannot check its password: {reason}"),
				)
			}
			Protection::Protected(account) => {
				let authority = self.gate.0.clone();
				let verdict = tokio::task::spawn_blocking(move || {
					authority.check(&account, password.expose())
				})
				.await
				.unwrap_or_else(|err| Verdict::Failed(format!("the check panicked: {err}")));
				match verdict {
					Verdict::Accepted => {
						tracing::info!(%client, %client_version, "unlock accepted");
						self.unlocked.send_replace(true);
						Message::Unlocked
					}
					Verdict::Rejected(reason) => {
						tracing::info!(%client, %client_version, %reason, "unlock refused");
						refused("$['password']", reason)
					}
					Verdict::Failed(reason) => {
						tracing::warn!(%client, %client_version, %reason, "unlock could not be checked; refused");
						refused(
							"$",
							format!("the device cannot check its password: {reason}"),
						)
					}
				}
			}
		}
	}
}

/// Answer a request the channel is not unlocked for: `locked`, logged with what was asked and the
/// client that asked (CPW, "What waits on an unlocked channel").
pub fn locked(stream: &str, asked: &str, peer: &Peer) -> Message {
	let (client, client_version) = peer.named();
	tracing::info!(stream, asked, %client, %client_version, "asked on a channel not unlocked; answered locked");
	Message::Locked
}

/// An `unlock` refused, at the part of it at fault (CPW, MSG).
fn refused(at: &str, reason: impl Into<String>) -> Message {
	Message::CannotAct {
		act: "unlock".to_owned(),
		at: at.to_owned(),
		reason: reason.into(),
	}
}

/// An authority a test sets.
#[cfg(test)]
pub struct Fake {
	protection: std::sync::Mutex<Protection>,
	password: std::sync::Mutex<String>,
}

#[cfg(test)]
impl Fake {
	pub fn set_protection(&self, protection: Protection) {
		*self.protection.lock().unwrap() = protection;
	}

	pub fn set_password(&self, password: &str) {
		*self.password.lock().unwrap() = password.to_owned();
	}
}

#[cfg(test)]
impl Authority for Fake {
	fn protection(&self) -> Protection {
		self.protection.lock().unwrap().clone()
	}

	fn check(&self, _: &str, password: &str) -> Verdict {
		if *self.password.lock().unwrap() == password {
			Verdict::Accepted
		} else {
			Verdict::Rejected("the password is wrong".to_owned())
		}
	}
}

/// Serve an unlock stream whose first message, `unlock` carrying `password`, has just been read,
/// until it ends. A client may try again on the same stream after `cannot-act` (CPW).
pub async fn serve<S>(
	stream: &mut S,
	lock: &Lock,
	peer: &Peer,
	password: Secret,
) -> Result<(), SessionError>
where
	S: AsyncRead + AsyncWrite + Unpin,
{
	let mut asked = Some(password);
	loop {
		if let Some(password) = asked.take() {
			let answer = lock.unlock(password, peer).await;
			write_message(stream, &answer.to_json())
				.await
				.map_err(|err| SessionError::Stream(err.to_string()))?;
		}
		let raw = match read_message(stream).await {
			Ok(Some(raw)) => raw,
			Ok(None) => return Ok(()),
			Err(err) => return Err(SessionError::Fault(err.to_string())),
		};
		match read::<Message>(&raw) {
			Ok(Reading::Message(Message::Unlock { password })) => asked = Some(password),
			Ok(Reading::Message(_)) => {
				// Nothing an unlock stream does anything about, which MSG makes a no-op.
				tracing::debug!("a message the unlock stream has nothing to do about");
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
