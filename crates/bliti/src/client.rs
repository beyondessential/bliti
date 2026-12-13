//! The client half of the channel: connect to a device over GATT and run a session against it.
//!
//! This exists so the whole of CHN can be exercised from the command line, against a real device
//! over real BLE, without a browser. The web application does the same thing through Web Bluetooth,
//! and both sit on the same [`bliti_core::channel`] stack, so what this proves the browser inherits.

use std::{
	collections::HashMap,
	io,
	pin::Pin,
	task::{Context, Poll},
};

use anyhow::{Context as _, Result, anyhow};
use bliti_core::{
	CHARACTERISTIC_UUID_CLIENT_TX, SERVICE_UUID,
	advertisement::{Advertised, Heard},
	channel::{
		envelope::{Reading, read},
		messages::{Message, Secret},
		readings::Entry,
		stream::{Mode, Streams, connect_initiator, multiplex, read_message, write_message},
	},
	qr::QrPayload,
	slot::{self, Allocated, CHARACTERISTIC_UUID_ALLOCATION},
};
use bluer::gatt::remote::Characteristic;
use futures::{
	AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt as _, SinkExt, Stream, StreamExt,
	channel::mpsc,
};

/// How long to wait for the host to discover what the peer offers, after the link is up.
const SERVICE_RESOLUTION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

/// A byte stream over a device's two characteristics: notifications in, writes out.
///
/// The mirror image of the device's own transport, and the same shape as far as everything above is
/// concerned.
struct GattClientTransport {
	/// The most one write carries on this link.
	chunk: usize,
	inbound: mpsc::Receiver<Vec<u8>>,
	outbound: mpsc::Sender<Vec<u8>>,
	pending: Vec<u8>,
	consumed: usize,
}

impl AsyncRead for GattClientTransport {
	fn poll_read(
		self: Pin<&mut Self>,
		cx: &mut Context<'_>,
		buf: &mut [u8],
	) -> Poll<io::Result<usize>> {
		let this = self.get_mut();
		loop {
			if this.consumed < this.pending.len() {
				let available = &this.pending[this.consumed..];
				let n = available.len().min(buf.len());
				buf[..n].copy_from_slice(&available[..n]);
				this.consumed += n;
				if this.consumed == this.pending.len() {
					this.pending.clear();
					this.consumed = 0;
				}
				return Poll::Ready(Ok(n));
			}
			match this.inbound.poll_next_unpin(cx) {
				Poll::Ready(Some(chunk)) => {
					this.pending = chunk;
					this.consumed = 0;
				}
				Poll::Ready(None) => return Poll::Ready(Ok(0)),
				Poll::Pending => return Poll::Pending,
			}
		}
	}
}

impl AsyncWrite for GattClientTransport {
	fn poll_write(
		self: Pin<&mut Self>,
		cx: &mut Context<'_>,
		buf: &[u8],
	) -> Poll<io::Result<usize>> {
		let this = self.get_mut();
		if buf.is_empty() {
			return Poll::Ready(Ok(0));
		}
		match this.outbound.poll_ready(cx) {
			Poll::Ready(Ok(())) => {}
			Poll::Ready(Err(_)) => return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into())),
			Poll::Pending => return Poll::Pending,
		}
		let chunk = &buf[..buf.len().min(this.chunk)];
		this.outbound
			.start_send(chunk.to_vec())
			.map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;
		Poll::Ready(Ok(chunk.len()))
	}

	fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
		self.get_mut()
			.outbound
			.poll_flush_unpin(cx)
			.map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))
	}

	fn poll_close(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
		self.get_mut()
			.outbound
			.poll_close_unpin(cx)
			.map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))
	}
}

/// Find the characteristic this client writes on a connected device, and be given the slot it is
/// notified on, with the most one write may carry on the link (CHN, "Transport").
async fn characteristics(
	device: &bluer::Device,
) -> Result<(Characteristic, Characteristic, usize)> {
	for service in device.services().await? {
		if service.uuid().await? != SERVICE_UUID {
			continue;
		}
		let mut found = HashMap::new();
		for characteristic in service.characteristics().await? {
			found.insert(characteristic.uuid().await?, characteristic);
		}
		let (Some(to_device), Some(allocation)) = (
			found.remove(&CHARACTERISTIC_UUID_CLIENT_TX),
			found.remove(&CHARACTERISTIC_UUID_ALLOCATION),
		) else {
			continue;
		};
		let (slot, mtu) = match Allocated::from_value(&allocation.read().await?)? {
			Allocated::Given { slot, mtu } => (slot, mtu),
			Allocated::Full => {
				return Err(anyhow!(
					"the device is serving as many clients as it can; try again later"
				));
			}
		};
		tracing::debug!(slot = slot.number(), mtu, "given a slot");
		let from_device = found.remove(&slot.uuid()).ok_or_else(|| {
			anyhow!(
				"the device gave slot {}, which it does not carry",
				slot.number()
			)
		})?;
		return Ok((to_device, from_device, slot::payload(mtu.into())));
	}
	Err(anyhow!("the device does not carry the bliti service"))
}

/// Hand every notification to the transport, in order, until either end goes.
///
/// A full channel waits rather than ends the channel: the device sends a burst as a session opens,
/// and a reader slower than that burst must still get all of it.
async fn forward(notifications: impl Stream<Item = Vec<u8>>, mut inbound: mpsc::Sender<Vec<u8>>) {
	let mut notifications = std::pin::pin!(notifications);
	while let Some(chunk) = notifications.next().await {
		if inbound.send(chunk).await.is_err() {
			break;
		}
	}
}

/// Find the device a QR code belongs to, by the matching of ADV.
///
/// A client cannot reach a device it has not heard: a peer has to be discovered before it can be
/// connected to. So finding it is part of connecting, and this is the same scan-then-match the web
/// application performs before it opens a channel.
async fn find(adapter: &bluer::Adapter, code: &QrPayload, seconds: u64) -> Result<bluer::Address> {
	// Discovery has to be running for names to be refreshed, but the events it emits are not enough
	// on their own: a device is announced once, and its name rides in the scan response, which can
	// arrive after the announcement. So the names of every device known are re-read while the scan
	// runs, rather than read once when it is announced.
	let _discovery = adapter.discover_devices().await?;
	let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(seconds);

	while tokio::time::Instant::now() < deadline {
		for address in adapter.device_addresses().await? {
			let device = adapter.device(address)?;
			let Some(name) = device.name().await.ok().flatten() else {
				continue;
			};
			let Some(advertised) = Advertised::from_local_name(&name) else {
				continue;
			};
			match advertised.heard_by(code) {
				Heard::Matches => {
					tracing::info!(%address, "matched the QR code");
					return Ok(address);
				}
				Heard::Other => {}
				Heard::Unsupported(marker) => tracing::warn!(
					%address,
					marker,
					"a bliti device at an unsupported version marker"
				),
			}
		}
		tokio::time::sleep(std::time::Duration::from_secs(3)).await;
	}
	Err(anyhow!("no device matching that QR code was heard"))
}

/// An open channel to a device, its hello already sent.
struct Channel {
	// Held so the connection to BlueZ outlives every use of the device.
	_session: bluer::Session,
	device: bluer::Device,
	streams: Streams,
}

/// Connect to a device, run the handshake, and name this client on its own hello stream.
async fn open(
	address: Option<bluer::Address>,
	code: &QrPayload,
	adapter_name: Option<&str>,
) -> Result<Channel> {
	let session = bluer::Session::new().await?;
	let adapter = match adapter_name {
		Some(name) => session.adapter(name)?,
		None => session.default_adapter().await?,
	};
	adapter.set_powered(true).await?;

	// A host keeps what it learned about a peer, and what it kept can be stale: a device it has
	// connected to before may never resolve its services again. Forgetting it first costs one
	// discovery and makes a connection attempt behave the same every time.
	let mut device = None;
	for attempt in 0..2 {
		let found = match address {
			Some(address) => address,
			None => find(&adapter, code, 20).await?,
		};
		let candidate = adapter.device(found)?;
		if !candidate.is_connected().await? {
			candidate
				.connect()
				.await
				.context("connecting to the device")?;
		}
		tracing::info!(address = %found, "connected");

		// Connecting is not the same as knowing what the peer offers: the host discovers the peer's
		// attributes after the link is up, and until it has there are no services to look through.
		let deadline = tokio::time::Instant::now() + SERVICE_RESOLUTION_TIMEOUT;
		let mut resolved = false;
		while tokio::time::Instant::now() < deadline {
			if candidate.is_services_resolved().await? {
				resolved = true;
				break;
			}
			tokio::time::sleep(std::time::Duration::from_millis(200)).await;
		}

		if resolved {
			device = Some(candidate);
			break;
		}
		if attempt == 0 {
			tracing::warn!("services did not resolve; forgetting the device and trying once more");
			let _ = candidate.disconnect().await;
			let _ = adapter.remove_device(found).await;
			tokio::time::sleep(std::time::Duration::from_secs(1)).await;
		}
	}
	let device = device.ok_or_else(|| anyhow!("the device's services were never resolved"))?;

	let (to_device, from_device, chunk) = characteristics(&device).await?;
	let notifications = from_device.notify().await?;

	// Pump notifications in and writes out, so the transport sees an ordinary byte stream.
	let (inbound_tx, inbound_rx) = mpsc::channel(64);
	let (outbound_tx, mut outbound_rx) = mpsc::channel::<Vec<u8>>(64);
	tokio::spawn(forward(notifications, inbound_tx));
	tokio::spawn(async move {
		while let Some(chunk) = outbound_rx.next().await {
			if to_device.write(&chunk).await.is_err() {
				break;
			}
		}
	});

	let transport = GattClientTransport {
		chunk,
		inbound: inbound_rx,
		outbound: outbound_tx,
		pending: Vec::new(),
		consumed: 0,
	};

	// Everything from here is the same stack the browser will run.
	let encrypted = connect_initiator(
		transport,
		&code.presence_token().pre_shared_key(),
		code.fingerprint(),
	)
	.await
	.map_err(|err| anyhow!("handshake failed: {err}"))?;
	tracing::info!("handshake complete");

	let (mut streams, driver) = multiplex(encrypted, Mode::Client);
	tokio::spawn(async move {
		let _ = driver.await;
	});

	// The client names itself on its own hello stream, without waiting to be asked and without waiting
	// for the device's hello. The device logs it and never acts on it (MSG).
	let mut hello_stream = streams.open().await?;
	let hello = Message::Hello {
		name: env!("CARGO_PKG_NAME").to_owned(),
		version: env!("BLITI_VERSION").to_owned(),
	};
	write_message(&mut hello_stream, &hello.to_json()).await?;

	Ok(Channel {
		_session: session,
		device,
		streams,
	})
}

/// Connect to a device, run the handshake, and exchange the milestone's two messages.
pub async fn connect(
	address: Option<bluer::Address>,
	code: &QrPayload,
	adapter_name: Option<&str>,
) -> Result<()> {
	let Channel {
		_session,
		device,
		mut streams,
	} = open(address, code, adapter_name).await?;

	// The device pushes its own hello and the default feed unprompted, each on its own stream (MSG).
	// Read whatever it pushes for a few seconds and print each message from its own description.
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
	while std::time::Instant::now() < deadline {
		let Ok(Some(mut stream)) =
			tokio::time::timeout(std::time::Duration::from_secs(1), streams.accept()).await
		else {
			continue;
		};
		tokio::spawn(async move {
			while let Ok(Some(raw)) = read_message(&mut stream).await {
				match read::<Message>(&raw) {
					Ok(Reading::Message(Message::Hello { name, version })) => {
						println!("device:   {name} {version}");
					}
					// Rendered from what each entry says about itself, with no list of names to match
					// against: a device that has gained an entry shows it here without this client
					// changing (NFO).
					Ok(Reading::Message(Message::Fact(entry) | Message::Reading(entry))) => {
						println!("{}", render(&entry));
					}
					Ok(Reading::Message(Message::EndOfBatch)) => println!("--"),
					Ok(Reading::Message(Message::Subscribe { topic })) => {
						println!("subscribe: {topic}");
					}
					// The configuration session of CFG. This diagnostic client opens none, so these are
					// noted but not acted on.
					Ok(Reading::Message(
						Message::Configure
						| Message::Configuration { .. }
						| Message::State { .. }
						| Message::Scan { .. }
						| Message::Survey { .. }
						| Message::Networks { .. }
						| Message::Spectrum { .. },
					)) => {
						println!("config:   a configuration-session message");
					}
					// An end saying it cannot do what it was asked (MSG).
					Ok(Reading::Message(Message::CannotAct { act, at, reason })) => {
						println!("cannot-act: {act} at {at}: {reason}");
					}
					Ok(Reading::Message(Message::CannotConfigure { at, reason })) => {
						println!("cannot-configure: at {at}: {reason}");
					}
					Ok(Reading::Message(Message::GoingAway { act, cause })) => {
						println!("going:    the device is carrying out {act} ({cause})");
					}
					// The power stream of CTL. This diagnostic client opens none.
					Ok(Reading::Message(
						Message::Power
						| Message::Acts { .. }
						| Message::Act { .. }
						| Message::Accepted,
					)) => {
						println!("power:    a power-stream message");
					}
					// The curve stream of CRV. This diagnostic client opens none.
					Ok(Reading::Message(
						Message::Curve
						| Message::Curves { .. }
						| Message::Load { .. }
						| Message::Reset,
					)) => {
						println!("curve:    a curve-stream message");
					}
					// The Tailscale stream of TSC. This diagnostic client opens none.
					Ok(Reading::Message(
						Message::Tailscale
						| Message::TailscaleActs { .. }
						| Message::TailscaleAct { .. }
						| Message::TailscaleAccepted
						| Message::TailscaleLoginLink { .. }
						| Message::TailscaleResult { .. }
						| Message::TailscaleFailed { .. },
					)) => {
						println!("tailscale: a Tailscale-stream message");
					}
					// The Tamanu stream of TMU. This diagnostic client opens none.
					Ok(Reading::Message(
						Message::Tamanu
						| Message::TamanuActs { .. }
						| Message::TamanuAct { .. }
						| Message::TamanuAccepted
						| Message::TamanuFailed { .. },
					)) => {
						println!("tamanu:   a Tamanu-stream message");
					}
					// The provisioning stream of PRS. This diagnostic client opens none.
					Ok(Reading::Message(
						Message::Provision
						| Message::ProvisionState { .. }
						| Message::ProvisionAct { .. }
						| Message::ProvisionAccepted,
					)) => {
						println!("provision: a provisioning-stream message");
					}
					// The unlock stream of CPW. This diagnostic client opens none here.
					Ok(Reading::Message(
						Message::Unlock { .. } | Message::Unlocked | Message::Locked,
					)) => {
						println!("unlock:   an unlock-stream message");
					}
					// A device newer than this build: passed over, or not acted on, but never fatal.
					Ok(Reading::Skipped(skip)) => println!("skipped:  {skip}"),
					Ok(Reading::Refused(refusal)) => println!("refused:  {refusal}"),
					// A device not speaking the protocol. The stream goes; the connection does not.
					Err(fault) => {
						println!("fault:    {fault}");
						break;
					}
				}
			}
		});
	}

	let _ = device.disconnect().await;
	Ok(())
}

/// Open a configuration session on a device (CFG) and relay it.
///
/// Each line of standard input is sent on the session stream as one message, verbatim, and each
/// message the device sends there is printed as it arrived, one per line. The session ends when
/// standard input does, which changes nothing the device holds (CFG).
/// Everything the device pushes on streams of its own is read and dropped.
///
/// With `unlock`, the device password is asked for at the terminal and the channel unlocked before
/// the session opens (CPW), asking again after each refusal.
pub async fn configure(
	address: Option<bluer::Address>,
	code: &QrPayload,
	adapter_name: Option<&str>,
	unlock: bool,
) -> Result<()> {
	let Channel {
		_session,
		device,
		mut streams,
	} = open(address, code, adapter_name).await?;

	if unlock {
		unlock_channel(&mut streams).await?;
	}

	let (mut from_device, mut to_device) = AsyncReadExt::split(streams.open().await?);
	write_message(&mut to_device, &Message::Configure.to_json()).await?;

	tokio::spawn(async move {
		while let Some(mut pushed) = streams.accept().await {
			tokio::spawn(async move { while let Ok(Some(_)) = read_message(&mut pushed).await {} });
		}
	});
	let printer = tokio::spawn(async move {
		while let Ok(Some(raw)) = read_message(&mut from_device).await {
			println!("{}", String::from_utf8_lossy(&raw));
		}
	});

	let (lines_tx, mut lines) = mpsc::channel::<String>(8);
	std::thread::spawn(move || {
		let mut lines_tx = lines_tx;
		for line in io::stdin().lines().map_while(Result::ok) {
			if futures::executor::block_on(lines_tx.send(line)).is_err() {
				break;
			}
		}
	});
	while let Some(line) = lines.next().await {
		let line = line.trim();
		if !line.is_empty() {
			write_message(&mut to_device, line.as_bytes()).await?;
		}
	}

	to_device.close().await?;
	printer.abort();
	let _ = device.disconnect().await;
	Ok(())
}

/// Unlock the channel on a stream of its own, asking for the password until the device accepts one
/// (CPW). The password is not kept past the answer.
async fn unlock_channel(streams: &mut Streams) -> Result<()> {
	let mut stream = streams.open().await?;
	loop {
		let password =
			tokio::task::spawn_blocking(|| rpassword::prompt_password("Device password: "))
				.await?
				.context("reading the device password")?;
		let message = Message::Unlock {
			password: Secret::new(password),
		};
		write_message(&mut stream, &message.to_json()).await?;
		let raw = read_message(&mut stream)
			.await?
			.ok_or_else(|| anyhow!("the device closed the unlock stream"))?;
		match read::<Message>(&raw) {
			Ok(Reading::Message(Message::Unlocked)) => {
				eprintln!("unlocked");
				break;
			}
			Ok(Reading::Message(Message::CannotAct { reason, .. })) => {
				eprintln!("refused: {reason}");
			}
			other => return Err(anyhow!("unexpected answer to unlock: {other:?}")),
		}
	}
	let _ = stream.close().await;
	Ok(())
}

/// One fact or reading, rendered from its own description.
///
/// Nothing here matches on an entry's name: a client that did could only show what it already knew
/// about, which is the property NFO exists to avoid.
fn render(entry: &Entry) -> String {
	let mut line = format!("{}: ", entry.name);
	match &entry.value {
		Some(value) => line.push_str(&show(value, &entry.kind, entry.unit.as_deref())),
		None => match entry.reason() {
			Some(why) => line.push_str(&format!(
				"{} ({why})",
				entry.status().unwrap_or("unavailable")
			)),
			None => line.push_str(entry.status().unwrap_or("unavailable")),
		},
	}
	if matches!(entry.status(), Some("warning" | "failed" | "broken")) {
		line.push_str("  [!]");
	}
	line
}

/// A value, drawn by its kind, with the unit the entry named for itself.
fn show(value: &serde_json::Value, kind: &str, unit: Option<&str>) -> String {
	use bliti_core::channel::readings::kind as k;
	match kind {
		k::FRACTION => value.as_f64().map_or_else(
			|| value.to_string(),
			|number| format!("{:.0}%", number * 100.0),
		),
		k::DURATION => value.as_f64().map_or_else(
			|| value.to_string(),
			|seconds| {
				let seconds = seconds as u64;
				format!("{}h {}m", seconds / 3600, (seconds % 3600) / 60)
			},
		),
		k::TEXT | k::DATETIME | k::IPV4 | k::IPV6 => value
			.as_str()
			.map_or_else(|| value.to_string(), ToOwned::to_owned),
		// A quantity, or a kind this build does not know: the value stringified, with the unit where
		// there is one (VIEW).
		_ => {
			let number = value
				.as_f64()
				.map_or_else(|| value.to_string(), |n| n.to_string());
			match unit {
				Some(unit) => format!("{number} {unit}"),
				None => number,
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[tokio::test]
	async fn a_burst_larger_than_the_channel_all_arrives_in_order() {
		let burst: Vec<Vec<u8>> = (0..=255u8).map(|n| vec![n]).collect();
		let (inbound_tx, mut inbound_rx) = mpsc::channel(1);
		let forwarding = tokio::spawn(forward(futures::stream::iter(burst.clone()), inbound_tx));

		// Read nothing until the whole burst is on offer, as a reader busy with the handshake would.
		tokio::task::yield_now().await;
		let mut received = Vec::new();
		while let Some(chunk) = inbound_rx.next().await {
			received.push(chunk);
		}
		forwarding.await.expect("forwarding panicked");
		assert_eq!(received, burst);
	}
}
