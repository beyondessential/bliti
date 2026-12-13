//! Where whether Bluetooth is off, and the window open now, are kept (BTC, "On and off").
//!
//! The two are kept apart, because they are: the [`Setting`] is kept on the system disk, so it
//! outlasts a reboot and a loss of power, and provisioning removes it, so a reprovisioned device
//! comes back on (PDSK). The [`Window`] is kept on the system disk too, as the milliseconds since
//! boot it was opened at with the boot it was opened in, so it outlasts a restart of bliti and a window
//! from an earlier boot reads as none. It is not under `/run`, since systemd empties the unit's
//! runtime directory on every stop, a restart included.

use std::{
	fs,
	io::{self, Write},
	path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// Where whether Bluetooth is off is kept.
pub const STATE_PATH: &str = "/var/lib/bliti/bluetooth.json";

/// Where the window open now is kept.
pub const WINDOW_PATH: &str = "/var/lib/bliti/bluetooth-window.json";

/// Where the kernel names the boot it is running.
const BOOT_ID_PATH: &str = "/proc/sys/kernel/random/boot_id";

/// Whether Bluetooth is off, kept across a reboot and a loss of power.
#[derive(Debug, Clone)]
pub struct Setting {
	path: PathBuf,
}

/// The window open now, kept across a restart of bliti and ended by a reboot.
#[derive(Debug, Clone)]
pub struct Window {
	path: PathBuf,
	/// The boot running now, where the kernel could name it.
	boot: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct StateFile {
	on: bool,
}

#[derive(Serialize, Deserialize)]
struct WindowFile {
	/// The boot the window was opened in.
	boot: String,
	/// Milliseconds since boot when the press that opened or last restarted the window came.
	opened: u64,
}

impl Setting {
	pub fn new(path: impl Into<PathBuf>) -> Self {
		Self { path: path.into() }
	}

	/// The file the daemon keeps.
	pub fn system() -> Self {
		Self::new(STATE_PATH)
	}

	/// The file the daemon of the system whose root filesystem is at `root` keeps, which is what
	/// provisioning reads and clears (PDSK).
	pub fn under(root: &Path) -> Self {
		Self::new(root.join(STATE_PATH.trim_start_matches('/')))
	}

	/// Whether Bluetooth is on, which it is where it has never been turned off.
	pub fn on(&self) -> io::Result<bool> {
		match fs::read(&self.path) {
			Ok(bytes) => serde_json::from_slice::<StateFile>(&bytes)
				.map(|file| file.on)
				.map_err(io::Error::other),
			Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(true),
			Err(err) => Err(err),
		}
	}

	/// Keep whether Bluetooth is on.
	pub fn set_on(&self, on: bool) -> io::Result<()> {
		write_atomically(&self.path, &StateFile { on })
	}

	/// Whether a setting is kept at all, as a device never turned off holds none.
	pub fn held(&self) -> io::Result<bool> {
		self.path.try_exists()
	}

	/// Forget whether Bluetooth was turned off, as provisioning does, so it is on (PDSK).
	pub fn forget(&self) -> io::Result<()> {
		match fs::remove_file(&self.path) {
			Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
			other => other?,
		}
		fs::File::open(self.path.parent().unwrap_or(Path::new(".")))?.sync_all()
	}
}

impl Window {
	/// The window kept at `path`, judged as of the boot named `boot`.
	#[cfg(test)]
	pub fn new(path: impl Into<PathBuf>, boot: impl Into<String>) -> Self {
		Self {
			path: path.into(),
			boot: Some(boot.into()),
		}
	}

	/// The window kept at `path` by a device that cannot tell which boot it is in.
	#[cfg(test)]
	pub fn of_an_unknown_boot(path: impl Into<PathBuf>) -> Self {
		Self {
			path: path.into(),
			boot: None,
		}
	}

	/// The file the daemon keeps, judged as of the boot running now.
	pub fn system() -> Self {
		let boot = fs::read_to_string(BOOT_ID_PATH)
			.map(|id| id.trim().to_owned())
			.inspect_err(
				|err| tracing::warn!(%err, "cannot tell which boot this is; no window will be kept"),
			)
			.ok()
			.filter(|id| !id.is_empty());
		Self {
			path: WINDOW_PATH.into(),
			boot,
		}
	}

	/// When the window open now was opened, where one is. A window opened in an earlier boot has
	/// ended (BTC), so it reads as none, and the file goes with the next change.
	pub fn opened(&self) -> io::Result<Option<u64>> {
		let boot = self.boot()?;
		match fs::read(&self.path) {
			Ok(bytes) => serde_json::from_slice::<WindowFile>(&bytes)
				.map(|file| (file.boot == boot).then_some(file.opened))
				.map_err(io::Error::other),
			Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
			Err(err) => Err(err),
		}
	}

	/// Keep the window open now, or that none is.
	pub fn set(&self, opened: Option<u64>) -> io::Result<()> {
		match opened {
			Some(opened) => write_atomically(
				&self.path,
				&WindowFile {
					boot: self.boot()?.to_owned(),
					opened,
				},
			),
			None => match fs::remove_file(&self.path) {
				Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
				_ => Ok(()),
			},
		}
	}

	/// The boot running now, without which no window can be told from one of an earlier boot.
	fn boot(&self) -> io::Result<&str> {
		self.boot
			.as_deref()
			.ok_or_else(|| io::Error::other("cannot tell which boot this is"))
	}
}

/// Write `value` to `path` so that a reader finds the old file or the new one, never a torn one, and
/// the new one survives a loss of power once this returns.
fn write_atomically(path: &Path, value: &impl Serialize) -> io::Result<()> {
	let directory = path.parent().unwrap_or(Path::new("."));
	make_directory(directory)?;
	let mut file = tempfile::NamedTempFile::new_in(directory)?;
	// Whether a device is off the air, and whether a window is open, are the daemon's alone.
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		file.as_file()
			.set_permissions(fs::Permissions::from_mode(0o600))?;
	}
	file.write_all(&serde_json::to_vec(value).map_err(io::Error::other)?)?;
	file.as_file().sync_all()?;
	file.persist(path).map_err(|err| err.error)?;
	fs::File::open(directory)?.sync_all()
}

/// Make `directory` and its parents where they are missing, readable only by the daemon. The mode
/// applies only to what this creates: on a device systemd makes the directory, and its mode is the
/// unit's StateDirectoryMode.
fn make_directory(directory: &Path) -> io::Result<()> {
	let mut builder = fs::DirBuilder::new();
	builder.recursive(true);
	#[cfg(unix)]
	{
		use std::os::unix::fs::DirBuilderExt;
		builder.mode(0o700);
	}
	builder.create(directory)
}
