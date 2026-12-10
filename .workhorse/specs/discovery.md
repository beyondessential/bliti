---
id: ADV
---

# Discovery and matching

A device not in [provisioning mode](overview.md#provisioning-mode) advertises continuously while its Bluetooth is on, and a client that holds a QR code computes the expected [advertised handle](overview.md#advertised-handle) from it and matches that against the advertisements it hears.

## Borrowed terms

| term | meaning |
| --- | --- |
| advertisement | The packet a BLE peripheral broadcasts so that scanners learn it is there. |
| scan response | A second packet a peripheral sends only when a scanner asks for one. |
| AD type | One element of an advertisement or scan response, each defined in Part A of the [Core Specification Supplement](https://www.bluetooth.com/specifications/specs/core-specification-supplement/). |
| flags, local name, service UUID, service data | Four such AD types: the mandatory discoverability bits, the name a device calls itself, the services it offers, and arbitrary bytes keyed by one of those service UUIDs. |
| legacy advertising | Advertising as it was before extended advertising, offering 31 bytes for the advertisement and 31 for the scan response. |

## What is advertised

A device MUST advertise a 128-bit service UUID identifying it as speaking bliti, in the advertisement rather than in the scan response.

A device not in [provisioning mode](overview.md#provisioning-mode) MUST carry its payload in the local name.

The payload MUST be nine bytes: the one-byte [version marker](overview.md#version-marker), then the eight-byte handle, rendered as 15 characters of base32 without padding.

A device MUST advertise the same local name for as long as it holds the same presence token.

A device MUST serve the local name it advertises as the value of the Device Name characteristic of its GAP service.

A device in provisioning mode advertises the local name [PRV](provisioning/overview.md) specifies in place of a payload.

> [!NOTE]
> A scan filter is applied to advertisement data and never to the scan response, so a service UUID a client filters on has to sit in the advertisement.
> The payload rides in the local name because a host, not a device, decides which element goes in which packet. On a legacy controller the mandatory flags take three bytes and a 128-bit service UUID eighteen, leaving ten of the advertisement's 31, while service data keyed by that same UUID would need 31 of its own before it fit anywhere. A local name costs two bytes of element header rather than eighteen of repeated UUID, and is the one element a host will place in the scan response.
> Eight bytes of handle makes a collision between two devices at one site implausible. The handle is not secret, so carrying it in the clear costs nothing.
> The marker comes first so that a client can read it however a later version lays out the bytes that follow.
> Because the name is fixed and follows from the QR code alone, a client that can only filter by name computes the whole of it before it listens.
> A host that connects to a device reads its Device Name and keeps it as the device's name, in place of the name it heard advertised. Were the two different, one connection would leave the host filtering on a name the device does not have.

## Matching

A client MUST read the version marker before comparing a handle, as [VER](version.md) requires.

A client MUST compute the handle from the QR code it holds, and compare that against the handle it read.

A client MUST match on the payload rather than on the peer's address.

A local name that is not a bliti payload MUST be passed over.

> [!NOTE]
> Matching on the payload means a client that is never shown the peer's address can still identify a device, and a device whose address rotates is still recognised.
> The cost to a client is one fast derivation for each version marker it considers, for each QR code held.

## Advertising continuously

A device not in provisioning mode MUST advertise whenever it is running and its Bluetooth is on, and during a window while its Bluetooth is off, as [BTC](control/bluetooth.md) specifies.

A device in provisioning mode advertises when [PRV](provisioning/overview.md) specifies.

A device MUST NOT lock a peer out after failed handshakes.

A device MUST bound the records it keeps of failed attempts.

> [!NOTE]
> Anyone in range can open a connection and begin a handshake that will fail. A lockout would let someone in range deny an operator their own device, which is worse than the attempts it would prevent, and unbounded recording would let them exhaust the device's storage instead.

## Address privacy

The privacy of the BLE address is a property of how the adapter is configured, which bliti neither sets nor depends on.

[SEC](security.md) specifies the information an observer gains either way.
