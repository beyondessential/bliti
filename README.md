# bliti

bliti provisions headless devices over Bluetooth Low Energy, anchored to a QR code carried on the
outside of the device. A device advertises an opaque handle, and a client that has scanned that
device's QR code, and only such a client, can recognise it among the advertisements it hears,
authenticate to it, and open a two-way channel.

The QR code stands in for the button press or on-screen code that other provisioning protocols use
to establish that the operator is physically present, because the devices bliti targets have neither
a button nor a screen. bliti is not an implementation of Improv Wi-Fi and does not interoperate
with it.

## The chain

Every value descends from an identifier the board's own firmware provides, under constants that are
public:

```
                            ┌──> presence token ──┬──> advertised handle (broadcast over BLE)
                            │    (in the QR code) └──> pre-shared key
board ID ──argon2id──> root ┤
(firmware)                  ├──> device static key ─┬──> key fingerprint
                            └──> device KEM key ────┘    (in the QR code)
```

The board ID is the strongest identifier the board offers: a TPM Endorsement Key, else written
one-time-programmable memory, else the Raspberry Pi device-tree serial. It appears in no QR payload and no
advertisement, and the derivation does not run backwards, so photographing a QR code does not yield
it, and cannot yield the device's keys either.

There is no fleet key and no authoritative per-device record. The whole chain is reproducible from
the board alone, so a QR code can be reproduced from the device itself rather than from a record of
what was issued, and anything a device stores about its own identity is a cache it can rebuild.

Above the link, the two ends run a Noise `NXpsk0` handshake: the client is authenticated by the
pre-shared key it derives from the presence token, and the device by the static key it sends, which
the client checks against the key fingerprint in the QR code. They then multiplex JSON messages over
streams either end can open.

## The crates

| crate | what it is |
| --- | --- |
| `bliti-core` | the protocol: board-ID sources, key schedule, advertisement payload, framing, Noise, streams |
| `bliti` | the daemon a device runs and the QR code generator, sharing that core |
| `bliti-web` | the browser client, as a wasm module |

`bliti-core` builds without its default features for wasm, which drops the argon2id derivation and
every board-ID backend: a client reads the presence token from the payload rather than deriving it.

## Hardware

bliti derives a device's identity from a hardware-backed board ID, and how good that identity is
depends entirely on what the board offers.

A device that is not a Raspberry Pi needs a TPM 2.0. Nothing else on such hardware qualifies as a
source, so the daemon refuses to run without one. Vendor identifiers such as an SMBIOS system UUID
are not used: on many machines they are a reformatting of a service tag that is printed on the
chassis and kept in asset registers, which makes them public rather than secret.

On Raspberry Pi hardware, write at least 64 bits of random data into the customer OTP region, or fit
a TPM. Either gives a board ID an attacker cannot search for. The device-tree serial is accepted as
a fallback so that boards already in the field keep working, but a Pi serial is a fixed structured
value rather than a secret, and a device identified by one carries a weaker guarantee. Do not choose
it for new deployments.

## Running a device

The daemon advertises whenever it is running and serves sessions to clients that authenticate:

```console
$ bliti daemon
```

`services/` holds the systemd unit and the two BlueZ configuration files it needs. bluetoothd has
to be peripheral-only, because a stack that resolves the connecting client's attributes in turn will
ask to pair, and no client bliti serves can pair. The drop-in points bluetoothd at the config
shipped here rather than editing `/etc/bluetooth/main.conf`, which is a package conffile.

The daemon derives its presence token on its first start after imaging, and after a board change;
every later start reads the cache. The derivation wants 2 GiB of memory at once, and the kernel
kills a process that asks for more than there is rather than failing the allocation, so the daemon
establishes there is room before it begins.

## Provisioning mode

A device booted from a provisioning medium runs provisioning mode in place of the daemon: it is
silent until the USER button (GPIO27) is pressed, then advertises for five minutes as
`ITI_PROVISION_<marker>_<suffix>`, the suffix being the last four characters of the board's QR
payload, and stops advertising when a client connects. A client or the console drives a run of the
steps an operator chooses, and the run carries on when either leaves, and across a reboot.

```console
$ bliti provision-mode --medium /media/provisioning --board-id-source raspberry-pi-serial
$ bliti provision    # on the device's console: choose the steps, answer prompts, watch the run
```

Only the provisioning image runs `provision-mode`, from `services/bliti-provision.service`. The
status LED shows the run: steady amber when no run is held, green blinking while it works, amber
blinking when it waits on a person, red blinking fast when it has failed, steady green when it has
finished.

## Generating a QR code

```console
$ bliti qr           # draw the QR code in the terminal
$ bliti qr --svg     # write it as SVG for printing
$ bliti board-id          # report which sources this board offers and which wins
```

`board-id` probes only, so it is instant even where a TPM would win: reading that value means
regenerating a key inside the TPM, and probing does not.

A QR code for a board whose ID comes from a TPM or from one-time-programmable memory can only be
generated with the board to hand. A platform serial can be known in advance, so those codes can
be printed from a list gathered beforehand.

## Clients

The browser client is the one an operator uses, because it runs without being installed first. It
reads a QR code with its own camera, or from the code's text typed in. It needs a secure context,
since neither the camera nor Web Bluetooth is available without one.

Run `just setup` once to install what a build needs, then `just build` to build it.

The `bliti` binary also carries the client half, for working on a device without a browser:

```console
$ bliti scan <code>       # find the device the code belongs to
$ bliti connect <code>    # open a channel to it
```

`<code>` is the text the QR code encodes, `BLITI:` followed by the payload, with or without the
prefix and in any case.

## Development

Building the daemon needs libdbus, tpm2-tss for the TPM board-ID source, and the PAM headers and
libclang for checking the control password. On Debian and Ubuntu:

```console
$ sudo apt install libdbus-1-dev libtss2-dev libpam0g-dev libclang-dev
```

The PAM feature is on by default too. A build without it cannot check the control password, so
control fails closed on any device whose control account has one.

The TPM feature is on by default, and deliberately: which board-ID sources a build can see decides
which one wins the precedence, so a build without it derives a different secret on a board that has
a TPM. A build without it refuses to derive on any board whose TPM it can see, rather than quietly
deriving the wrong secret.

To build the daemon for a 64-bit Arm device from any host with podman or docker:

```console
$ just build-device                   # target/device/aarch64-unknown-linux-gnu/release/bliti
$ just install-device ubuntu@<device> # and install it as the device's own, restarting it
```

It builds in a container carrying Ubuntu's arm64 dbus and tpm2-tss (`crates/bliti/Containerfile`),
so the host needs no libraries of its own for the target.

```console
$ cargo test
$ cargo clippy --all-targets --all-features
```

What the system requires is specified in [`.workhorse/specs/`](.workhorse/specs/), starting with
[the overview](.workhorse/specs/overview.md). Each module names the spec it implements. The specs
are the description of what is correct; the code is one implementation of it.

## Licence

[GPL-3.0-or-later](./COPYING).
