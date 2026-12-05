---
id: BLI
---

# bliti device provisioning

bliti provisions headless devices over Bluetooth Low Energy, anchored to a QR code carried on the outside of the device.

## Requirements notation

The key words MUST, MUST NOT, REQUIRED, SHALL, SHALL NOT, SHOULD, SHOULD NOT, RECOMMENDED, NOT RECOMMENDED, MAY and OPTIONAL in bliti's specifications are to be interpreted as described in BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119), [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) when, and only when, they appear in all capitals, as here.

## External documents

| document | covers |
| --- | --- |
| [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174) | the requirement keywords above |
| [The Noise Protocol Framework](https://noiseprotocol.org/noise.html), revision 34 | the handshake of [CHN](channel.md) |
| [Post-Quantum Noise](https://doi.org/10.1145/3548606.3560577) | the KEM tokens of the handshake of [CHN](channel.md) |
| [Bluetooth Core Specification](https://www.bluetooth.com/specifications/specs/core-specification-6-3/) | GATT and the Attribute Protocol, Volume 3 Parts G and F, under [CHN](channel.md) |
| [yamux](https://github.com/hashicorp/yamux/blob/master/spec.md) | the streams of [CHN](channel.md) |
| [Core Specification Supplement](https://www.bluetooth.com/specifications/specs/core-specification-supplement/) | the advertising data types of [ADV](discovery.md) |
| [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106) | the argon2id derivation of [KEY](key-schedule.md) |
| [the BLAKE3 specification](https://github.com/BLAKE3-team/BLAKE3-specs) | the key derivations of [KEY](key-schedule.md) |
| [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final) | the device KEM key of [KEY](key-schedule.md), and the KEMs of the handshake of [CHN](channel.md) |
| [FIPS 205](https://csrc.nist.gov/pubs/fips/205/final) | the device reserve key of [KEY](key-schedule.md) |
| [RFC 4648](https://www.rfc-editor.org/rfc/rfc4648) | the base32 rendering of [QR](qr-code.md) and [ADV](discovery.md) |
| [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259) | the JSON of [MSG](messages.md) |
| [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339) | the image's date and the board's record in [PRS](provisioning/stream.md) |
| ISO/IEC 18004 | the QR code symbology of [QR](qr-code.md) |
| ISO 3166-1 | the country codes of the regulatory domain in [NET](network/overview.md) |
| IEEE 802.11 | the wireless networks a device joins and the access point it runs, under [WLAN](network/wireless.md) and [HOT](network/hotspot.md) |
| [ZXing barcode contents](https://github.com/zxing/zxing/wiki/Barcode-Contents#wi-fi-network-config-android-ios-11) | the Wi-Fi network URI of the hotspot's QR code in [VIEW](device-view.md) |

## Terminology

### Client

The software an operator uses to provision a device.

### Device

The headless machine bliti provisions.

### Operator

The person physically at a device, using a client to reach it.

### Generator

The tool that turns a board ID into a QR code for printing.
Defined in [QR](qr-code.md).

### Board ID

The identifier a board's own firmware provides.
Defined in [BID](board-id.md).

### Presence token

The credential carried in a device's QR code.
Defined in [KEY](key-schedule.md).

### Key fingerprint

The digest of a device's keys carried in its QR code, against which a client authenticates the device.
Defined in [KEY](key-schedule.md).

### Advertised handle

The value a device broadcasts.
Defined in [KEY](key-schedule.md).

### Payload version

The number identifying the layout of a QR payload and the key schedule it was derived under.
Defined in [VER](version.md).

### Version marker

The number identifying the version of the protocol a device speaks.
Defined in [VER](version.md).

### Configuration document

The declarative description of a device's network that a client reads and writes.
Defined in [NET](network/overview.md).

### Candidate

One way a device might attach to a network.
Defined in [LINK](network/attachment.md).

### Simple network screens

The screens through which an operator puts a device on a network by cable, by joining a wireless network, or by sharing its hotspot.
Defined in [NSET](network/setup.md).

### Provisioning medium

The removable storage, a USB stick or an SD card, that a device boots from to run provisioning mode.
Defined in [PMED](provisioning/medium.md).

### Provisioning mode

The state in which a device booted from a provisioning medium takes an operator through setting itself up.
Defined in [PRV](provisioning/overview.md).

### Provisioning token

The credential every device in provisioning mode uses in place of a presence token.
Defined in [PRV](provisioning/overview.md).

### USER button

The button on a device's board that puts it on the air in provisioning mode.
Defined in [PRV](provisioning/overview.md).

### Run

One carrying out, by a device in provisioning mode, of the steps an operator chose.
Defined in [RUN](provisioning/run.md).

### Step

One unit of work of a run.
Defined in [RUN](provisioning/run.md).
