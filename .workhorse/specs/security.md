---
id: SEC
---

# Security properties

The [presence token](overview.md#presence-token) is the only credential in the system, and a device in [provisioning mode](overview.md#provisioning-mode) uses the [provisioning token](overview.md#provisioning-token) in its place.

## What is guaranteed

The guarantees below hold against an adversary without a cryptographically relevant quantum computer; what such an adversary gains is specified in [A quantum computer reaches what the token protects](#a-quantum-computer-reaches-what-the-token-protects).

### An operator can pick out their device

An operator who has scanned a device's QR code can identify that device among every device advertising nearby.

Upheld by the handle derivation of [KEY](key-schedule.md) and the matching of [ADV](discovery.md).

### The link reveals neither the secret nor the session

A listener on the BLE link learns neither the presence token nor the contents of a session.

Upheld by the handshake of [CHN](channel.md), which sends the secret in neither direction and encrypts everything after itself.

### A recorded advertisement is not a session

An attacker who records or replays an advertisement obtains no session from it, because completing the handshake requires the presence token.

Upheld by [CHN](channel.md).

### A recovered secret does not open past sessions

Recovering a presence token does not decrypt a session recorded before it was recovered.

Upheld by the forward secrecy of the handshake in [CHN](channel.md).

### The QR code does not reveal the board ID

Reading the QR code does not yield the [board ID](overview.md#board-id), and does not yield it even to someone who knows the derivation constants.
The board ID appears in no QR payload, in no advertisement, and nowhere else reachable without access to the device.

Upheld by the derivation of [KEY](key-schedule.md), which does not run backwards, and by the payload of [QR](qr-code.md).

### An observer cannot tell which device it hears

An observer who has not scanned a device's QR code cannot tell which device an advertisement belongs to.

Upheld by the handle derivation of [KEY](key-schedule.md), which yields nothing about the presence token or the board ID.

### A photograph does not permit impersonation

Someone holding a device's QR code, or a photograph of one, cannot complete a handshake as that device.

Upheld by the device static key of [KEY](key-schedule.md), whose private half descends from the board ID and appears in no QR code, by the key fingerprint, which no other key can be found to match, and by the handshake of [CHN](channel.md), which authenticates the device's key against the fingerprint.

### A photograph does not open another operator's session

Someone holding a device's QR code, or a photograph of one, cannot read or alter a session another client holds with that device.

Upheld by the handshake of [CHN](channel.md), whose session keys depend on both ends' ephemeral keys and on the device static key, none of which the QR code yields.

### A session runs at the version the client chose

An attacker cannot make a client and a device complete a handshake under a [version marker](overview.md#version-marker) other than the one the client chose from the marker the device advertises.

Upheld by the prologue of [CHN](channel.md) and the agreement of [VER](version.md#agreeing-on-a-version-marker).

### Compromising one device tells nothing about another

There is no fleet key and no authoritative per-device record.
Each device's presence token derives from its own board ID alone, so recovering one device's secret, or its board ID, yields nothing about any other device.

Upheld by the derivation of [KEY](key-schedule.md).

## Where the guarantees stop

### Holding the token opens a session

Anyone holding a device's presence token can open a session with that device.

A photograph of the QR code yields the token, because the code carries it outright.

A client that has read the code holds the token as well.
The web application keeps it in its tab's storage for the life of that tab, as [WEB](web-app.md) specifies.
Anyone who can read that storage can open a session, just as with a photograph of the code.

> [!NOTE]
> The tab only holds the code while the operator is working with the device, which is when they already have the code in front of them. Closing the tab deletes it.

The provisioning client keeps the payload of each board it makes a label for, in the browser's local storage, until an operator removes it, as [PSHT](provisioning/sheet.md) specifies.
Anyone who can read that storage can open a session with each of those boards.
The payload also crosses the provisioning channel in the result of the step `label`, to whichever client holds the device's one channel, as [PLBL](provisioning/label.md) specifies.

> [!NOTE]
> The labels are kept so that a lost or jammed sheet can be printed again without taking a board apart.
> The recovery passphrase crosses the same channel in the board's record, and is kept nowhere in the browser.

### A provisioning device is not authenticated

Any client in range of a device in provisioning mode can open a session with it while it advertises, because every such device uses the provisioning token and sends a key no client checks.
The client that connects first holds the device's one channel, and can ask the device to carry out any step, under [RUN](provisioning/run.md).

A device advertises only after the button on it is pressed, for five minutes at most, and stops at the first connection, as [PRV](provisioning/overview.md) specifies.

> [!NOTE]
> The suffix in the name of such a device is public, so it identifies the board to an observer and authenticates nothing.
> Physical presence at the device is what an operator offers in place of a QR code.

### A session changes how the device is reached

Anyone who can open a session can ask the device to turn Tailscale off, to log out of it, or to sign in to a tailnet of their choosing, under [TSC](control/tailscale.md).
They can thereby take the device out of the fleet's reach, or into a tailnet that is not the fleet's, unless the device is configured to accept one tailnet only.

An auth key an operator supplies to sign a device in crosses the channel, which encrypts it as [CHN](channel.md) specifies, and a device does not keep it.

> [!NOTE]
> The same session can already restart, reboot or power off the device, under [CTL](control/power.md). What a Tailscale act adds is the device's place on the network the fleet uses to reach it.

### A session can interrupt the facility's software

Anyone who can open a session can ask the device to start Tamanu or restart it, under [TMU](control/tamanu.md).
Tamanu may be unavailable, wholly or in part, while it restarts.

> [!NOTE]
> The same session can already reboot or power off the device, under [CTL](control/power.md), which takes Tamanu away with it. A Tamanu act reaches the same software without taking the rest of the device.

### A session can take a device off the air

Anyone who can open a session can turn the device's Bluetooth off, under [BTC](control/bluetooth.md), which ends every session and keeps the device off the air until someone presses the USER button inside it.

Anyone who presses that button can open a session during the window it opens, provided they hold the presence token, and can turn Bluetooth on again.

> [!NOTE]
> The same session can already power the device off, under [CTL](control/power.md), which also needs someone at the device to undo. What Bluetooth off adds is a device that goes on running everything else while no client can reach it.

### The board ID yields everything

Anyone who learns a device's board ID can derive that device's root, and so its presence token and every one of its device keys.

Any software on a device can read its board ID, so anyone who has had access to a device can obtain it.

> [!NOTE]
> Physical access therefore still permits impersonation. The device's keys only close the path that needs no access at all.

### A device's presence is not hidden

An observer who has not scanned the QR code can still tell that some bliti device is present, because the service UUID is advertised in the clear so that clients can filter a scan on it.

A device whose Bluetooth is off, as [BTC](control/bluetooth.md) specifies, advertises nothing outside a window, so there is nothing for a scan to filter on and nothing to recognise it by.
The controller stays powered, and nothing is claimed here about what else an observer close enough to probe the radio may learn of it.

### A device can be followed

A device's handle is fixed for as long as its presence token is, as [ADV](discovery.md) specifies.
An observer who has not scanned the QR code can therefore recognise a device each time they hear it, and follow it over time and from place to place, whether or not the adapter's address rotates.

An observer gains nothing beyond recognising the device.
The handle reveals nothing about the presence token, and holding it opens nothing, because a session needs the token from the QR code.

> [!NOTE]
> A handle that changes would stop an observer following a device, and would equally stop a browser's chooser from being narrowed to the one device whose QR code was read, because the chooser can only filter on a name known before it opens. Picking out the device outweighs hiding it.

### A quantum computer reaches what the token protects

The handshake of [CHN](channel.md) rests on X25519, which an adversary with a cryptographically relevant quantum computer can break.

Such an adversary who does not hold the presence token gains nothing from it: the pre-shared key enters every session key, and the token is out of reach of a quantum search, other than a search for the board ID as [A board ID can be searched for](#a-board-id-can-be-searched-for) specifies.

Such an adversary who holds the presence token, as a photograph of the code gives, can decrypt a session recorded before or after obtaining it, and can recover the device static private key from the key the device sends and complete a handshake as that device.

Such an adversary can also decrypt any provisioning session it records, because every client holds the provisioning token.

> [!NOTE]
> The key fingerprint also commits to a post-quantum key and to a hash-based reserve key, as [KEY](key-schedule.md) specifies, so a protocol version whose handshake authenticates the device by either closes both, for every QR code already printed, as [VER](version.md) allows.
> No later version protects a session recorded under this one.

### An older version is only as strong as its handshake

An attacker who can complete the handshake of an older version marker as a device can advertise that marker for it, and a client that implements that marker connects under it.

A client is protected from such a version only by ceasing to implement it, as [VER](version.md#agreeing-on-a-version-marker) has it.

### A board ID can be searched for

Search here means exhaustive enumeration, not consulting a record: an attacker derives the advertised handle for each candidate board ID in turn and compares it against a handle observed on the air.

Because the derivation constants are public, that attack needs neither the device's QR code nor physical access to it.
A recorded handshake serves as well as a recorded advertisement does, because either lets a candidate be tested offline.

The attack is held back only by the cost of one derivation multiplied by the size of the board ID's space, both specified in [KEY](key-schedule.md).

Where a board ID comes from a TPM Endorsement Key or from written one-time-programmable memory, that space is large enough that the scheme does not depend on the derivation cost.

Where it comes from a platform serial, the guarantee rests on the derivation cost, and that cost does not make every such board safe.
A Raspberry Pi 4 or 5 serial occupies its full width and is out of reach.
A serial that collapses to a short value, as on earlier boards, is small enough to be searched by an adversary willing to spend on it, and no parameters tolerable on a provisioning path change that.

### Compressed sizes carry a signal about content

The channel compresses the messages it carries, as [CHN](channel.md) specifies, so the bytes crossing the link vary with a message's content and not with its length alone.

An observer counts notifications rather than messages, which is coarser than a compressed size for each: one context spans every stream, and its output is chunked for the link rather than at message boundaries.

An observer learns nothing of a message's content, and something of how much of it the compression context had already seen.

> [!NOTE]
> The attacks that recover a secret from compressed sizes need input an attacker chooses to share a context with the secret. Neither direction offers that: the presence token is never sent, and each end compresses only the messages it chose to send.

### What a handshake proves

A handshake proves that the device holds a static key derived from its own board ID, and that the client holds that device's presence token.

A board ID is not verified directly and cannot be, because it is absent from the QR payload and the derivation does not run backwards.
