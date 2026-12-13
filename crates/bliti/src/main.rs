//! bliti: QR-anchored BLE device provisioning.
//!
//! Two things live in this binary: the daemon a device runs, and the QR code generator. They share
//! the board-ID precedence and the key schedule in `bliti-core`, which is what makes the QR code a
//! generator prints match the handle the device advertises.
//!
//! Behaviour is specified under `.workhorse/specs/`.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

mod battery;
mod carrier;
mod facts;
mod gatt;
mod gpio;
mod identity;
mod network;
mod password;
mod power;
mod provision;
mod qr;
mod sampler;
mod session;
mod tailscale;
mod tamanu;

#[cfg(target_os = "linux")]
mod client;
#[cfg(target_os = "linux")]
mod device;

#[derive(Debug, Parser)]
#[command(name = "bliti", version = env!("BLITI_VERSION"), about = "QR-anchored BLE device provisioning")]
struct Cli {
	#[command(subcommand)]
	command: Command,

	/// Where the derived root is cached.
	#[arg(long, global = true, default_value_os_t = identity::default_cache_path())]
	cache: PathBuf,
}

/// What configures the network beneath a configuration session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum NetworkBackend {
	/// Configure nothing.
	Inert,
	/// iwd, hostapd and systemd-networkd.
	Stack,
}

#[derive(Debug, Subcommand)]
enum Command {
	/// Advertise over BLE and serve provisioning sessions.
	Daemon {
		/// Bluetooth adapter to use. Defaults to the system's first.
		#[arg(long)]
		adapter: Option<String>,

		/// Where the held network configuration is kept.
		#[arg(long, default_value_os_t = network::session::default_path())]
		network: PathBuf,

		/// What configures the network: `inert` leaves it as the image brought it up and refuses every
		/// proposal, `stack` drives iwd, hostapd and systemd-networkd.
		#[arg(long, value_enum, default_value_t = NetworkBackend::Inert)]
		network_backend: NetworkBackend,

		/// The one tailnet this device accepts. A device signed in to another refuses to start, and one
		/// that is asked to sign in to another signs out of it again.
		#[arg(long)]
		tailnet: Option<String>,

		/// The machine a Tailscale ping tests where the client names none.
		#[arg(long, default_value = tailscale::PING_DEFAULT)]
		ping_default: String,

		/// The account whose password unlocks control. Defaults to the regular account with the
		/// lowest user ID.
		#[arg(long)]
		control_account: Option<String>,
	},

	/// Run provisioning mode: stay silent until the USER button is pressed, then advertise for five
	/// minutes, and carry out the runs an operator chooses. Only the provisioning image runs this.
	ProvisionMode {
		/// Bluetooth adapter to use. Defaults to the system's first.
		#[arg(long)]
		adapter: Option<String>,

		/// Where the provisioning medium is mounted. A run's state is kept on it.
		#[arg(long)]
		medium: PathBuf,

		/// Which kind of source this board's ID is to come from. A weaker source is never used.
		#[arg(long, value_enum)]
		board_id_source: BoardIdArg,

		/// Where the console reaches this daemon.
		#[arg(long, default_value = provision::SOCKET)]
		socket: PathBuf,

		/// When the image on the provisioning medium was built, as its manifest's `BUILT` records it,
		/// in UTC. A client refuses to provision from an image a month old or more, by its date.
		#[arg(long)]
		image_built: jiff::Timestamp,
	},

	/// Drive a provisioning run from this console: choose the steps, answer their prompts, and watch
	/// them. Goes through the running provisioning mode daemon.
	Provision {
		/// Where the daemon listens for the console.
		#[arg(long, default_value = provision::SOCKET)]
		socket: PathBuf,
	},

	/// Write out the battery curve document in force, load one, or reset to the curve this build
	/// carries. Goes through the running daemon where one answers, so it takes effect at once, and
	/// works on the curve file otherwise.
	BatteryCurve {
		#[command(subcommand)]
		action: CurveAction,

		/// Where the daemon listens for the command line.
		#[arg(long, default_value_os_t = battery::cli::Paths::default().socket)]
		socket: PathBuf,

		/// The curve file, worked on directly where no daemon answers.
		#[arg(long, default_value_os_t = battery::cli::Paths::default().store)]
		curve_file: PathBuf,
	},

	/// Print the QR code for the board this runs on.
	Qr {
		/// Write the QR code to stdout as SVG, the image alone, rather than drawing it in the
		/// terminal.
		#[arg(long)]
		svg: bool,
	},

	/// Report which board ID source this board offers and which one wins, without deriving anything.
	BoardId,

	/// Report what this device's radios can do, and the network capabilities stated from them, as
	/// JSON. Only asks: nothing about the radios or the network is changed.
	Probe,

	/// Render a network configuration document and put it in force, for trying the stack on a
	/// device by hand. Verifies nothing and records nothing, and the daemon replaces it on its next
	/// apply.
	NetworkApply {
		/// The configuration document, as JSON.
		document: PathBuf,

		/// The candidates to bring up, by position in `attachments`. A wireless one goes on the radio
		/// it names, else the first, or on the one given as `N@interface`.
		#[arg(long, value_delimiter = ',')]
		active: Vec<String>,

		/// The radio to run the hotspot on, by its wireless interface. Unset, the one the hotspot
		/// names, else the first able to run one.
		#[arg(long)]
		hotspot: Option<String>,

		/// The channel the wireless client on the hotspot's radio is on, as `2ghz:6`, for a hotspot
		/// that has to follow it.
		#[arg(long)]
		station_channel: Option<String>,
	},

	/// Scan for the device a QR code belongs to. The client half of discovery, without a browser.
	Scan {
		/// The text of the device's QR code, as its code encodes it or as a person typed it.
		code: String,

		/// How long to listen for.
		#[arg(long, default_value_t = 10)]
		seconds: u64,

		/// Bluetooth adapter to use. Defaults to the system's first.
		#[arg(long)]
		adapter: Option<String>,
	},

	/// Open a configuration session on a device: each line of standard input is sent as one message,
	/// and each message the device answers with is printed as it arrived. The session ends with
	/// standard input.
	Configure {
		/// The text of the device's QR code, as its code encodes it or as a person typed it.
		code: String,

		/// The device's address, as reported by `scan`. Found by matching the QR code when absent.
		#[arg(long)]
		address: Option<String>,

		/// Bluetooth adapter to use. Defaults to the system's first.
		#[arg(long)]
		adapter: Option<String>,

		/// Ask for the device password and unlock the channel before the session opens, so its
		/// secrets are sent and proposals are taken.
		#[arg(long)]
		unlock: bool,
	},

	/// Open a channel to a device and exchange the milestone's two messages.
	Connect {
		/// The text of the device's QR code, as its code encodes it or as a person typed it.
		code: String,

		/// The device's address, as reported by `scan`. Found by matching the QR code when absent.
		#[arg(long)]
		address: Option<String>,

		/// Bluetooth adapter to use. Defaults to the system's first.
		#[arg(long)]
		adapter: Option<String>,
	},
}

/// Which kind of board ID source a device in provisioning mode takes its board ID from (PRV).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum BoardIdArg {
	/// The TPM Endorsement Key.
	TpmEndorsementKey,
	/// One-time-programmable memory that has been written.
	OneTimeProgrammable,
	/// The Raspberry Pi serial.
	RaspberryPiSerial,
}

impl From<BoardIdArg> for bliti_core::board_id::SourceKind {
	fn from(arg: BoardIdArg) -> Self {
		match arg {
			BoardIdArg::TpmEndorsementKey => Self::TpmEndorsementKey,
			BoardIdArg::OneTimeProgrammable => Self::OneTimeProgrammable,
			BoardIdArg::RaspberryPiSerial => Self::RaspberryPiSerial,
		}
	}
}

/// What `battery-curve` is asked to do (CRV, "At the device").
#[derive(Debug, Subcommand)]
enum CurveAction {
	/// Write the curve document in force to standard output, as JSON.
	Export,
	/// Load a curve document.
	Import {
		/// The curve document, as JSON, or `-` to read it from standard input.
		#[arg(value_name = "FILE|-")]
		file: PathBuf,
	},
	/// Return to the curve this build carries, holding no charging curve.
	Reset,
}

fn main() -> Result<()> {
	tracing_subscriber::fmt()
		.with_env_filter(
			tracing_subscriber::EnvFilter::try_from_env("BLITI_LOG")
				.unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
		)
		.with_writer(std::io::stderr)
		.init();

	let cli = Cli::parse();
	let runtime = tokio::runtime::Runtime::new()?;
	runtime.block_on(run(cli))
}

async fn run(cli: Cli) -> Result<()> {
	match cli.command {
		Command::BoardId => board_id(),
		Command::Probe => probe().await,
		Command::NetworkApply {
			document,
			active,
			hotspot,
			station_channel,
		} => {
			network_apply(
				&document,
				&active,
				hotspot.as_deref(),
				station_channel.as_deref(),
			)
			.await
		}
		Command::Qr { svg } => make_qr(&cli.cache, svg),
		Command::BatteryCurve {
			action,
			socket,
			curve_file,
		} => battery_curve(action, socket, curve_file).await,
		Command::ProvisionMode {
			adapter,
			medium,
			board_id_source,
			socket,
			image_built,
		} => {
			provision_mode(
				adapter,
				medium,
				board_id_source.into(),
				socket,
				image_date(image_built),
			)
			.await
		}
		Command::Provision { socket } => provision_console(&socket).await,
		Command::Daemon {
			adapter,
			network,
			network_backend,
			tailnet,
			ping_default,
			control_account,
		} => {
			let tailscale = tailscale::Options {
				tailnet,
				ping_default,
				state_dir: cli.cache.parent().map(PathBuf::from),
			};
			daemon(
				&cli.cache,
				&network,
				network_backend,
				adapter.as_deref(),
				tailscale,
				control_account,
			)
			.await
		}
		Command::Scan {
			code,
			seconds,
			adapter,
		} => scan(&code, seconds, adapter.as_deref()).await,
		Command::Connect {
			code,
			address,
			adapter,
		} => connect(&code, address.as_deref(), adapter.as_deref()).await,
		Command::Configure {
			code,
			address,
			adapter,
			unlock,
		} => configure(&code, address.as_deref(), adapter.as_deref(), unlock).await,
	}
}

/// Report what the radios can do, and the capabilities a configuration session would state (NET).
#[cfg(target_os = "linux")]
async fn probe() -> Result<()> {
	use network::{probe, wired};

	let radios = probe::Nl80211::connect()?
		.radios(&Default::default())
		.await?;
	let wired = wired::interfaces(std::path::Path::new(wired::SYS_CLASS_NET));
	let capabilities = probe::capabilities(&radios, &wired, &probe::Backend::stack());
	for radio in &radios {
		eprintln!("{radio:#?}");
	}
	println!("{}", serde_json::to_string_pretty(&capabilities)?);
	Ok(())
}

/// Render `document` for the candidates named, and apply it with the running system's own stack.
#[cfg(target_os = "linux")]
async fn network_apply(
	document: &std::path::Path,
	active: &[String],
	hotspot: Option<&str>,
	station_channel: Option<&str>,
) -> Result<()> {
	use bliti_core::channel::config::Document;
	use network::{apply, probe, render, wired};

	let text = std::fs::read_to_string(document).context("reading the document")?;
	let raw: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text)?;
	let document =
		Document::parse(&raw).map_err(|e| anyhow::anyhow!("{} (at {})", e.reason, e.at))?;

	let radios = probe::Nl80211::connect()?
		.radios(&Default::default())
		.await?;
	let wired = wired::interfaces(std::path::Path::new(wired::SYS_CLASS_NET));
	let hardware = probe::render_hardware(&radios, &wired, render::Paths::system());
	let selection = network_selection(&document, &hardware, active, hotspot, station_channel)?;

	let rendered = render::render(&document, &hardware, &selection)?;
	let changes = tokio::task::spawn_blocking(move || {
		let mut system = apply::Linux::new()?;
		apply::apply(
			&rendered,
			&hardware,
			std::path::Path::new(apply::STATE),
			&mut system,
		)
		.map_err(anyhow::Error::from)
	})
	.await??;
	println!("{changes:#?}");
	Ok(())
}

/// The selection `network-apply` is asked for.
#[cfg(target_os = "linux")]
fn network_selection(
	document: &bliti_core::channel::config::Document,
	hardware: &network::render::Hardware,
	active: &[String],
	hotspot: Option<&str>,
	station_channel: Option<&str>,
) -> Result<network::render::Selection> {
	use bliti_core::channel::config::AttachmentKind;
	use network::render;

	let first = hardware.radios.first().map(|radio| radio.station.as_str());
	let mut links = std::collections::BTreeMap::new();
	for given in active {
		let (index, on) = match given.split_once('@') {
			Some((index, on)) => (index, Some(on)),
			None => (given.as_str(), None),
		};
		let index: usize = index
			.parse()
			.with_context(|| format!("{given:?} is not a candidate"))?;
		let attachment = document
			.attachments
			.get(index)
			.with_context(|| format!("the document has no candidate {index}"))?;
		let interface = match &attachment.kind {
			AttachmentKind::WiredDynamic { interface }
			| AttachmentKind::WiredStatic { interface, .. } => interface.as_str(),
			AttachmentKind::Wireless(wireless) => on
				.or(wireless.interface.as_deref())
				.or(first)
				.context("this device has no radio")?,
		};
		links.insert(interface.to_owned(), index);
	}

	let hotspot = document.enabled_hotspot().and_then(|document| {
		hotspot
			.or(document.interface.as_deref())
			.or_else(|| {
				hardware
					.radios
					.iter()
					.find(|radio| radio.access_point.is_some())
					.map(|radio| radio.station.as_str())
			})
			.map(str::to_owned)
	});
	let mut channels = std::collections::BTreeMap::new();
	if let Some(text) = station_channel {
		let radio = hotspot.clone().context(
			"a station channel is for the hotspot's radio, and nothing runs the hotspot",
		)?;
		let (band, number) = text.split_once(':').context("a channel is `band:number`")?;
		let band = match band {
			"2ghz" => render::Band::TwoPointFour,
			"5ghz" => render::Band::Five,
			other => anyhow::bail!("{other:?} is not a band"),
		};
		channels.insert(
			radio,
			render::Channel {
				band,
				number: number.parse()?,
			},
		);
	}
	Ok(render::Selection {
		links,
		hotspot,
		channels,
	})
}

#[cfg(not(target_os = "linux"))]
async fn network_apply(
	_document: &std::path::Path,
	_active: &[String],
	_hotspot: Option<&str>,
	_station_channel: Option<&str>,
) -> Result<()> {
	anyhow::bail!("applying a network configuration needs Linux")
}

#[cfg(not(target_os = "linux"))]
async fn probe() -> Result<()> {
	anyhow::bail!("probing radios needs nl80211, which only Linux has")
}

/// Carry out a `battery-curve` action, a refusal failing with its reason.
async fn battery_curve(action: CurveAction, socket: PathBuf, store: PathBuf) -> Result<()> {
	let action = match action {
		CurveAction::Export => battery::cli::Action::Export,
		CurveAction::Import { file } => {
			battery::cli::Action::Import(battery::cli::read_document(&file)?)
		}
		CurveAction::Reset => battery::cli::Action::Reset,
	};
	let paths = battery::cli::Paths { socket, store };
	battery::cli::run(action, &paths, &mut std::io::stdout().lock()).await
}

/// Report what the board offers. Probes only: no source value is read, so this is safe and instant
/// even where the winning source is a TPM.
fn board_id() -> Result<()> {
	use bliti_core::board_id::{BoardIdSource, strongest_present};

	identity::guard_unreadable_sources()?;
	let sources = identity::sources();
	for source in &sources {
		let presence = source.probe()?;
		println!("{:>28}  {presence:?}", source.kind().to_string());
	}

	let refs: Vec<&dyn BoardIdSource> = sources.iter().map(AsRef::as_ref).collect();
	match strongest_present(&refs)? {
		Some(kind) => println!("\nwinning source: {kind}"),
		None => println!("\nno usable source: this board cannot derive a QR code"),
	}
	Ok(())
}

/// Print the QR code for this board, deriving its root if the cache does not already hold it.
fn make_qr(cache: &std::path::Path, svg: bool) -> Result<()> {
	let identity = identity::establish(cache).context("establishing this board's identity")?;
	if identity.derived {
		tracing::info!(source = %identity.kind, "derived this board's root");
	}

	let payload = bliti_core::qr::QrPayload::new(
		identity.keys.presence_token.clone(),
		identity.keys.fingerprint(),
	);
	qr::write(&payload, svg, &mut std::io::stdout().lock()).context("writing the QR code")
}

#[cfg(target_os = "linux")]
async fn daemon(
	cache: &std::path::Path,
	network: &std::path::Path,
	backend: NetworkBackend,
	adapter: Option<&str>,
	tailscale: tailscale::Options,
	control_account: Option<String>,
) -> Result<()> {
	device::run(cache, network, backend, adapter, tailscale, control_account).await
}

/// The date an image was built on, which a client judges its age by: the UTC date its manifest's
/// `BUILT` falls on.
fn image_date(built: jiff::Timestamp) -> jiff::civil::Date {
	built.to_zoned(jiff::tz::TimeZone::UTC).date()
}

#[cfg(target_os = "linux")]
async fn provision_mode(
	adapter: Option<String>,
	medium: PathBuf,
	board_id_source: bliti_core::board_id::SourceKind,
	socket: PathBuf,
	image_built: jiff::civil::Date,
) -> Result<()> {
	provision::daemon::run(provision::daemon::Options {
		adapter,
		medium,
		board_id_source,
		socket,
		image_built,
	})
	.await
}

#[cfg(not(target_os = "linux"))]
async fn provision_mode(
	_adapter: Option<String>,
	_medium: PathBuf,
	_board_id_source: bliti_core::board_id::SourceKind,
	_socket: PathBuf,
	_image_built: jiff::civil::Date,
) -> Result<()> {
	anyhow::bail!("provisioning mode runs on Linux, against BlueZ")
}

#[cfg(unix)]
async fn provision_console(socket: &std::path::Path) -> Result<()> {
	provision::console::run(socket).await
}

#[cfg(not(unix))]
async fn provision_console(_socket: &std::path::Path) -> Result<()> {
	anyhow::bail!("the provisioning console runs on the provisioning system, which is Unix")
}

/// Read a QR code from its text, as its code encodes it or as a person typed it (QR, "Reading").
fn read_qr(given: &str) -> Result<bliti_core::qr::QrPayload> {
	bliti_core::qr::QrPayload::read(given).context("reading the QR code")
}

#[cfg(target_os = "linux")]
async fn scan(code: &str, seconds: u64, adapter: Option<&str>) -> Result<()> {
	device::scan(&read_qr(code)?, seconds, adapter).await
}

#[cfg(target_os = "linux")]
async fn connect(code: &str, address: Option<&str>, adapter: Option<&str>) -> Result<()> {
	let payload = read_qr(code)?;
	let address = address
		.map(str::parse::<bluer::Address>)
		.transpose()
		.context("reading the device address")?;
	client::connect(address, &payload, adapter).await
}

#[cfg(target_os = "linux")]
async fn configure(
	code: &str,
	address: Option<&str>,
	adapter: Option<&str>,
	unlock: bool,
) -> Result<()> {
	let payload = read_qr(code)?;
	let address = address
		.map(str::parse::<bluer::Address>)
		.transpose()
		.context("reading the device address")?;
	client::configure(address, &payload, adapter, unlock).await
}

#[cfg(not(target_os = "linux"))]
async fn configure(
	_code: &str,
	_address: Option<&str>,
	_adapter: Option<&str>,
	_unlock: bool,
) -> Result<()> {
	anyhow::bail!("configuring runs on Linux, against BlueZ")
}

#[cfg(not(target_os = "linux"))]
async fn connect(_s: &str, _a: Option<&str>, _t: &str, _ad: Option<&str>) -> Result<()> {
	anyhow::bail!("connecting runs on Linux, against BlueZ")
}

#[cfg(not(target_os = "linux"))]
async fn scan(_code: &str, _seconds: u64, _adapter: Option<&str>) -> Result<()> {
	anyhow::bail!("scanning runs on Linux, against BlueZ")
}

#[cfg(not(target_os = "linux"))]
async fn daemon(
	_cache: &std::path::Path,
	_network: &std::path::Path,
	_backend: NetworkBackend,
	_adapter: Option<&str>,
	_tailscale: tailscale::Options,
	_control_account: Option<String>,
) -> Result<()> {
	anyhow::bail!("the bliti daemon runs on Linux, against BlueZ")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn image_built_takes_the_manifest_built_and_its_utc_date() {
		let cli = Cli::try_parse_from([
			"bliti",
			"provision-mode",
			"--medium",
			"/mnt/provision",
			"--board-id-source",
			"tpm-endorsement-key",
			"--image-built",
			"2026-10-30T23:59:59Z",
		])
		.unwrap();
		let Command::ProvisionMode { image_built, .. } = cli.command else {
			panic!("not provision-mode");
		};
		assert_eq!(image_date(image_built), jiff::civil::date(2026, 10, 30));
	}

	#[test]
	fn image_built_refuses_a_bare_date() {
		assert!(
			Cli::try_parse_from([
				"bliti",
				"provision-mode",
				"--medium",
				"/mnt/provision",
				"--board-id-source",
				"tpm-endorsement-key",
				"--image-built",
				"2026-10-30",
			])
			.is_err()
		);
	}
}
