//! The control account, read from the operating system's own account files.
//!
//! Read afresh each time control's protection is decided, so a password set, changed or removed over
//! SSH counts at once (CPW). Reading the files rather than asking PAM is what lets protection be
//! decided without trying a password.

use std::{fs, io, path::PathBuf};

use super::{Authority, Protection, Verdict};

/// The range of user IDs for accounts people log in with, where `login.defs` does not say.
const LOGIN_RANGE: (u32, u32) = (1000, 60000);

/// The operating system's accounts, under `root`.
pub struct System {
	/// The account `--control-account` named, if any.
	named: Option<String>,
	root: PathBuf,
}

impl System {
	pub fn new(named: Option<String>) -> Self {
		Self {
			named,
			root: PathBuf::from("/etc"),
		}
	}

	fn read(&self, file: &str) -> io::Result<String> {
		fs::read_to_string(self.root.join(file))
	}

	fn decide(&self) -> Protection {
		let range = match self.read("login.defs") {
			Ok(defs) => login_range(&defs),
			Err(err) if err.kind() == io::ErrorKind::NotFound => LOGIN_RANGE,
			Err(err) => return Protection::Failed(format!("reading login.defs: {err}")),
		};
		let passwd = match self.read("passwd") {
			Ok(passwd) => passwd,
			Err(err) => return Protection::Failed(format!("reading the account list: {err}")),
		};
		let accounts = parse_passwd(&passwd);
		let Some(account) = control_account(&accounts, self.named.as_deref(), range) else {
			return Protection::Open;
		};
		// Only read where the account keeps its password there, so a device whose control account is
		// missing is open even where the shadow file is unreadable.
		let shadow = if account.password == "x" {
			match self.read("shadow") {
				Ok(shadow) => parse_shadow(&shadow)
					.into_iter()
					.find(|entry| entry.name == account.name),
				Err(err) => return Protection::Failed(format!("reading the shadow file: {err}")),
			}
		} else {
			None
		};
		match protection_of(account, shadow.as_ref(), today()) {
			// Nothing here can check the password, so control fails closed and says why (CPW).
			#[cfg(not(all(target_os = "linux", feature = "pam")))]
			Protection::Protected(_) => Protection::Failed(NO_PAM.to_owned()),
			protection => protection,
		}
	}
}

impl Authority for System {
	fn protection(&self) -> Protection {
		self.decide()
	}

	#[cfg(all(target_os = "linux", feature = "pam"))]
	fn check(&self, account: &str, password: &str) -> Verdict {
		super::pam::check(account, password)
	}

	#[cfg(not(all(target_os = "linux", feature = "pam")))]
	fn check(&self, _: &str, _: &str) -> Verdict {
		Verdict::Failed(NO_PAM.to_owned())
	}
}

#[cfg(not(all(target_os = "linux", feature = "pam")))]
const NO_PAM: &str = "this build of bliti cannot check passwords";

/// One line of `passwd`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
	pub name: String,
	pub uid: u32,
	/// `x` where the password is kept in the shadow file.
	pub password: String,
}

/// One line of `shadow`. Day counts are days since 1970-01-01, absent where the field is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shadow {
	pub name: String,
	pub password: String,
	pub last_change: Option<i64>,
	pub max: Option<i64>,
	pub inactive: Option<i64>,
	pub expire: Option<i64>,
}

/// `UID_MIN` and `UID_MAX` from `login.defs`, each defaulting where it is not set.
pub fn login_range(defs: &str) -> (u32, u32) {
	let value = |key: &str| {
		defs.lines()
			.map(str::trim)
			.filter(|line| !line.starts_with('#'))
			.filter_map(|line| {
				let mut words = line.split_whitespace();
				(words.next() == Some(key))
					.then(|| words.next())
					.flatten()
					.and_then(|value| value.parse().ok())
			})
			.next_back()
	};
	(
		value("UID_MIN").unwrap_or(LOGIN_RANGE.0),
		value("UID_MAX").unwrap_or(LOGIN_RANGE.1),
	)
}

pub fn parse_passwd(passwd: &str) -> Vec<Account> {
	passwd
		.lines()
		.filter_map(|line| {
			let mut fields = line.split(':');
			let name = fields.next()?.to_owned();
			let password = fields.next()?.to_owned();
			let uid = fields.next()?.parse().ok()?;
			(!name.is_empty()).then_some(Account {
				name,
				uid,
				password,
			})
		})
		.collect()
}

pub fn parse_shadow(shadow: &str) -> Vec<Shadow> {
	shadow
		.lines()
		.filter_map(|line| {
			let fields: Vec<&str> = line.split(':').collect();
			let day = |index: usize| fields.get(index).and_then(|field| field.parse().ok());
			Some(Shadow {
				name: (*fields.first()?).to_owned(),
				password: (*fields.get(1)?).to_owned(),
				last_change: day(2),
				max: day(4),
				inactive: day(6),
				expire: day(7),
			})
		})
		.collect()
}

/// The control account: the one named, or the regular account with the lowest user ID (CPW).
pub fn control_account<'a>(
	accounts: &'a [Account],
	named: Option<&str>,
	(min, max): (u32, u32),
) -> Option<&'a Account> {
	match named {
		Some(named) => accounts.iter().find(|account| account.name == named),
		None => accounts
			.iter()
			.filter(|account| (min..=max).contains(&account.uid))
			.min_by_key(|account| account.uid),
	}
}

/// Whether `account` protects control, on day `today` (CPW, "Protected, open and failed").
pub fn protection_of(account: &Account, shadow: Option<&Shadow>, today: i64) -> Protection {
	let hash = match (account.password.as_str(), shadow) {
		(_, Some(shadow)) => shadow.password.as_str(),
		("x", None) => {
			return Protection::Failed(format!(
				"the control account {} has no shadow entry",
				account.name
			));
		}
		(hash, None) => hash,
	};
	// Empty is no password; `!` and `*` lead a locked account or one never given a password.
	if hash.is_empty() || hash.starts_with('!') || hash.starts_with('*') {
		return Protection::Open;
	}
	if let Some(shadow) = shadow
		&& disabled(shadow, today)
	{
		return Protection::Open;
	}
	Protection::Protected(account.name.clone())
}

/// Whether the account has expired, or sat inactive past its password's expiry long enough to be
/// disabled, by the rules `pam_unix` applies.
fn disabled(shadow: &Shadow, today: i64) -> bool {
	if shadow
		.expire
		.is_some_and(|expire| expire >= 0 && today >= expire)
	{
		return true;
	}
	match (shadow.last_change, shadow.max, shadow.inactive) {
		(Some(last), Some(max), Some(inactive)) if last != 0 && max >= 0 && inactive >= 0 => {
			today - last > max + inactive
		}
		_ => false,
	}
}

/// Days since 1970-01-01.
fn today() -> i64 {
	jiff::Timestamp::now().as_second() / 86_400
}
