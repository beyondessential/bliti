---
id: NET
---

# Network configuration

A client configures a device's network over the channel of [CHN](../channel.md): the networks it attaches to, the hotspot it runs, the addresses it holds and the resolvers it queries.

This spec covers the configuration document and the rules every part of it obeys.
[LINK](attachment.md) specifies how a device attaches to a network, [WLAN](wireless.md) which wireless networks it may join, [HOT](hotspot.md) the hotspot, and [CFG](session.md) the exchange a client configures through.
[NSCR](screen.md) specifies how our client handles all of it, and [NSET](setup.md) the simple network screens our client offers over it.

## The document

A device's network configuration MUST be one declarative document covering the whole device.

A client MUST configure a device by sending that document whole, and a device MUST make its running configuration match the configuration the document describes.

Applying a document a device is already running MUST NOT change anything.

> [!NOTE]
> One document for the device rather than one per interface lets the ordering of [LINK](attachment.md) span links, which an ordering held inside any one of them could not express.
> Sending it whole leaves a client nothing to sequence, and makes a repeated write a no-op, which lets a client read, edit and write back without tracking the members it touched.

## What an absent member means

An absent entity MUST be read as removed: a device MUST forget a wireless network the document does not carry.

An absent setting MUST be read as unset, and a device MUST supply its own behaviour for it.

> [!NOTE]
> The two readings are opposite, and both are needed. A hotspot carrying no band is one the device chooses a band for, not one with no band.

## The document's members

| member | type | required | meaning |
| --- | --- | --- | --- |
| `attachments` | array | yes | the ordered candidates of [LINK](attachment.md) |
| `hotspot` | object | no | the hotspot of [HOT](hotspot.md); absent means the device runs none |
| `regulatory-domain` | string | no | the domain the radio operates under, as an ISO 3166-1 alpha-2 code |

A device whose `regulatory-domain` is unset MUST restrict its radio to the operation every domain permits, except that it MAY operate under the domain of the country named by an access point its wireless client has joined, for as long as it stays joined.

> [!NOTE]
> The operator is the party standing in the country, and a device imaged elsewhere has no other way of its own to learn it.
> Restricting an unset device to the intersection leaves it legal wherever it is switched on, at the cost of channels it could have used.
> An access point the device has joined is already transmitting where the device stands, so the country it names is not the device's to overrule.

## Capabilities

A device MUST state its capabilities when a configuration session opens, as [CFG](session.md) specifies.

A device MUST refuse a document asking for anything it did not state, as [CFG](session.md) specifies, and MUST NOT apply any part of it.

A device MUST apply the whole of the configuration it holds, and MUST NOT run a configuration that differs from it.

A device MUST omit from its capabilities anything the platform beneath it cannot carry out.

Capabilities MUST be an object carrying:

| member | type | required | meaning |
| --- | --- | --- | --- |
| `document` | object | yes | the members a document may carry, as below |
| `radios` | object | no | the device's radios, keyed by the wireless interface of each; absent where it has none |
| `acts` | object | yes | the acts of [CFG](session.md) the device performs, keyed by message type |

`document` MUST mirror the document, carrying at each of its members:

| capabilities carry | meaning |
| --- | --- |
| nothing | the member is not supported |
| `true` | the member is supported with any value the document admits |
| an array | the member is supported with exactly these values |
| an object | the member is supported, and constrained member by member |
| an object keyed by the member's values | the member is supported with these values, each holding the constraints its siblings are held to under that value |

An array in the document MUST be mirrored by the constraints on its elements.

A member whose value decides the constraints its siblings are held to MUST be mirrored keyed by its values: an attachment's `kind`, a security `kind`, a wireless `interface`, and a hotspot's `interface` and `band` are such members.

A kind present in capabilities MUST support every member the document requires of that kind, and capabilities MUST list only its optional members and constrained values; for `enterprise` that is `eap` alone, each method carrying the members [WLAN](wireless.md) gives it.

A document leaving a keyed member unset MUST be treated as within capabilities where any of that member's keys admits the rest of the document.

A device treating a document as outside its capabilities MUST name in `at` the first member capabilities do not cover.

Two rules of [HOT](hotspot.md) relate the hotspot to the wireless candidates, which the mirror cannot express: a radio whose `alongside` is `one-at-a-time` carrying both, and a radio whose `alongside` is `shared-channel` carrying a hotspot's `band`, `channel` or `channel-width` beside a wireless candidate it could carry.
A device MUST treat a document within the mirror but breaking either rule as outside its capabilities, naming in `at` the member [HOT](hotspot.md) gives.

Each entry of `radios` MUST carry:

| member | type | required | meaning |
| --- | --- | --- | --- |
| `model` | string | yes | the adapter's model |
| `bands` | array | yes | the bands the radio can use, as [HOT](hotspot.md) names bands |
| `alongside` | string | where the radio can run an access point | `independent`, `shared-channel` or `one-at-a-time`, as [HOT](hotspot.md) requires it be reported |

`acts` MUST mirror each act's message as `document` mirrors the document: `scan` and `survey` keyed by `interface` with the radios able to do each.

> [!NOTE]
> A client that has been told a device's capabilities has no reason to ask for more, which removes partial application and the unhonoured setting as outcomes, and makes the document's declarative reading true rather than aspirational.
> The rule reaches into the controls a client draws: a setting absent from a device's capabilities is one the client does not offer, rather than one it offers and the device quietly overrides. A setting whose fate depended on something that changes while nobody is watching would be the worst kind to offer.

## Secrets

The secrets of a configuration are the `passphrase` of a wireless network secured by `psk`, `sae` or `psk-sae`, and the `password`, `client-key` and `client-key-passphrase` of one secured by `enterprise`, as [WLAN](wireless.md) defines them.

A device MUST report the secrets its configuration holds in full on a channel unlocked under [CPW](../control/password.md).

On a channel that is not unlocked, a device MUST carry each secret its configuration holds as `null`.

A device MUST report the hotspot's passphrase in full on every channel.

A device MUST answer with `cannot-configure`, at the member, a proposal that carries `null` for a secret.

> [!NOTE]
> The presence token is read from a sticker, and a photograph of it is as good as the sticker, so holding it does not show that someone is at the device. A site's network secrets let whoever holds them join its networks, or act as the device on them, long after they have gone.
> The hotspot's passphrase is meant to be read aloud and handed to whoever needs to join, as [SHARE](share.md) has it.
> A client unlocks the channel before it proposes, and the device then sends the secrets it withheld, as [CFG](session.md) has it, so writing back the document it read stays the ordinary path.

## The model is the contract

The document MUST be the contract a device is held to, and a device MUST map it onto whatever configures its network.

> [!NOTE]
> A document that deferred to the facilities of a particular network stack would constrain no re-implementation, and would change meaning whenever the image beneath it changed.
