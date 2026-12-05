---
id: CHN
---

# Authenticated channel

Once a client has matched a device by its [advertised handle](overview.md#advertised-handle), as specified in [ADV](discovery.md), the two authenticate to each other and open a channel carrying application messages.

## Borrowed terms

| term | meaning |
| --- | --- |
| characteristic | A GATT attribute holding a value that a peer can read, write, or be notified of, with the operations it permits declared alongside it. |
| notification | A transfer the GATT server initiates to send a characteristic value to a client, which the client does not acknowledge. The acknowledged counterpart is an indication. |
| write, write without response | The two ATT operations by which a client sends a characteristic value. The device acknowledges a write; it does not acknowledge a write without response. |
| ATT_MTU | The largest ATT protocol data unit the two ends have negotiated for a connection. The payload of one operation is three bytes smaller. |
| pairing, bonding | The Security Manager procedures that encrypt a link and store keys for reconnecting to the same peer later. |
| KEM, encapsulation key, decapsulation key, ciphertext | A key-encapsulation mechanism, and the public key, the private key and the encapsulated output of one, as [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final) defines them for ML-KEM. |
| peripheral, central | The GAP roles: a peripheral advertises and accepts connections, a central scans and initiates them. These are separate from the GATT server and client roles. |

## Authentication

Client and device MUST run the hybrid handshake below, built on [The Noise Protocol Framework](https://noiseprotocol.org/noise.html) revision 34 and the KEM tokens of [Post-Quantum Noise](https://doi.org/10.1145/3548606.3560577), with the client as initiator and the device as responder:

```text
-> psk, e
<- ekem, e, ee, s, es
-> skem
```

The Noise protocol name MUST be `Noise_hybridNXpsk0_25519+MLKEM768_ChaChaPoly_BLAKE2s`, and the prologue MUST be empty.

The device's static keys MUST be the device static key and the device KEM key of [KEY](key-schedule.md), which the device holds and sends in the handshake.

The pre-shared key MUST be the pre-shared key of [KEY](key-schedule.md).

The first and third handshake messages MUST carry an empty payload, and the second MUST carry the device reserve public key of [KEY](key-schedule.md) as its payload.

A device in [provisioning mode](overview.md#provisioning-mode) takes its static keys from [PRV](provisioning/overview.md), and its pre-shared key from the provisioning token.

Having read the second message, a client holding a QR code MUST compute the key fingerprint of [KEY](key-schedule.md) from the X25519 public key and the encapsulation key the device sent in `s` and the reserve public key it sent as the payload of that message, and MUST compare it against the key fingerprint in the QR code.
Where the two differ, the client MUST fail the handshake, and MUST NOT send anything further.
The client MUST report that failure as it reports any other failed handshake.

A device whose handshake with a client fails MUST end that client's connection.

A client MUST treat its channel as open, and the device as authenticated, only once it has decrypted a transport message from the device.

The handshake gives the session forward secrecy.

The security properties this upholds, and their limits, are specified in [SEC](security.md).

> [!NOTE]
> The two credentials authenticate different things. The device's keys prove it holds something derived from its own board ID, which nothing in the QR code yields. The pre-shared key proves the client read that device's code.
> With the pre-shared key at position zero, a client without it fails at the first message, so the device runs no key exchange for it and never sends it its keys.
> The device's keys travel encrypted, so a listener without the pre-shared key sees neither.

### Hybrid tokens

Each Diffie-Hellman MUST be X25519, and each KEM MUST be ML-KEM-768, the ephemeral and the static alike.

The tokens MUST be processed as Noise revision 34 processes them, except for these:

| token | the sender | the receiver |
| --- | --- | --- |
| `e` | generates an X25519 and an ML-KEM-768 key pair, writes the X25519 public key and then the encapsulation key, and calls `MixHash` then `MixKey` on the X25519 public key, then `MixHash` then `MixKey` on the encapsulation key | reads the two in the same order and processes them the same way |
| `s` | writes its X25519 public key and then its encapsulation key, each through `EncryptAndHash` | reads and decrypts the two in the same order |
| `ekem` | encapsulates to the receiver's ephemeral encapsulation key, writes the ciphertext unencrypted, and calls `MixHash` on the ciphertext and then `MixKey` on the shared secret | reads the ciphertext, decapsulates it with its ephemeral decapsulation key, and processes both the same way |
| `skem` | encapsulates to the receiver's static encapsulation key, writes the ciphertext through `EncryptAndHash`, and calls `MixKeyAndHash` on the shared secret | reads and decrypts the ciphertext, decapsulates it with its static decapsulation key, and processes the shared secret the same way |

An X25519 public key MUST be written in its 32-byte encoding of [RFC 7748](https://www.rfc-editor.org/rfc/rfc7748), an ML-KEM-768 encapsulation key and ciphertext in their 1184-byte and 1088-byte encodings of [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final), and the reserve public key in its 32-byte encoding of [FIPS 205](https://csrc.nist.gov/pubs/fips/205/final).
The three handshake messages are therefore 1232, 3600 and 1120 bytes, and a receiver MUST fail the handshake on a handshake message of any other length.

`MixKey` and `MixKeyAndHash` MUST accept input key material of any length, and MUST pass an encapsulation key to `HKDF` whole.

Each end MUST fail the handshake on an encapsulation key that fails the input checks of [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final), before encapsulating to it.

> [!NOTE]
> Every X25519 and every ML-KEM shared secret feeds the same chaining key, so the session keys stay secret while either exchange holds.
> Nothing encapsulates to the device's ephemeral encapsulation key; it travels because a hybrid `e` carries both keys.
> ML-KEM decapsulation does not report a wrong ciphertext: it yields a shared secret the sender does not hold, so the decryption that follows in the same message fails, which for the third message is its empty payload.
>
> Only the device can decapsulate the third message, but nothing it sends in the handshake depends on that, so a client's handshake can complete against someone who has broken X25519 and cannot derive the session keys. The device's first transport message, its hello under [MSG](messages.md), is the first that proves its KEM key, which is why the one handshake payload, the reserve public key, is checked against the fingerprint and otherwise left unused.

## Send rate

A device MUST NOT put more than 40 KiB of notification payload on the air in any one-second window, across all its channels.

A device that reaches the ceiling MUST hold the remainder until the window allows it, and MUST NOT discard it.

> [!NOTE]
> The ceiling counts payload bytes rather than notifications because the link spends air time, which the notification count does not track. A peer may coalesce many notifications into one ATT protocol data unit, so at the same count a device can occupy the air anywhere from one unit to dozens depending on how large each notification is and on whether the peer coalesces at all, neither of which the device is told. Bytes track the air time the device is asking for, across peers that differ in both.
> Past roughly 60 KiB a second a peer stops being reliable rather than merely slow: delivery becomes erratic, notifications begin to go missing, and the connection is eventually lost to a supervision timeout. Where that happens varies between connections at a fixed rate, so the ceiling sits far enough below it to stay out of that region rather than close enough to be efficient near it. Below it a link runs steadily for as long as it is asked to.
> The ceiling does not bind in ordinary operation. A peer slower than this paces the device by taking notifications more slowly, and the device clears its backlog at whatever rate that peer allows. The ceiling only matters for a peer fast enough to be driven into the unreliable region, which is the only case where sending harder ends the session instead of filling it.
> A device with a backlog therefore clears it more slowly, because a slow reading beats a dropped session.

## Transport

The channel MUST run over GATT, under the service UUID of [ADV](discovery.md), using these characteristics:

| characteristic | UUID | direction |
| --- | --- | --- |
| client transmit | `973bed6f-f4f9-4cae-b237-1b51701a77f5` | written by the client, carrying bytes to the device |
| slot allocation | `7f0c7b93-87a1-40d3-abcb-f8381c30824f` | read by the client, naming its device transmit slot |
| device transmit, slot 0 to 7 | `a7aabad6-3fc2-4c9b-953b-03a70a193e00` to `a7aabad6-3fc2-4c9b-953b-03a70a193e07` | notified on by the device, carrying bytes to the client |

GATT is specified in Volume 3, Part G of the [Bluetooth Core Specification](https://www.bluetooth.com/specifications/specs/core-specification-6-3/), and the Attribute Protocol beneath it, including the ATT_MTU negotiation referred to below, in Volume 3, Part F.
The device MUST accept both a write with response and a write without response on the client transmit characteristic, and a client MAY use either.

The device MUST offer eight device transmit characteristics, the slots, each UUID ending in its slot number.
A read of the slot allocation characteristic MUST answer three bytes, the number of the slot given to the reading client, then the ATT_MTU the device has negotiated with that client as two bytes, big-endian, or an empty value where no slot is free.
A client MUST read the slot allocation characteristic before subscribing, and MUST subscribe only to the slot it was given.
Subscribing to its slot starts a client's channel.

Each direction is a stream of bytes.
The sender MUST chunk it into writes or notifications whose payload is at most the negotiated ATT_MTU less the three-byte ATT header.
A sender SHOULD fill each chunk to that size where it has the bytes to.
A client that cannot learn the negotiated ATT_MTU from its own stack MUST take it from the slot allocation.
The receiver MUST concatenate the chunks in the order they arrive and read messages out of the result; a chunk boundary is not a message boundary.

> [!NOTE]
> A client waits for each write with response to be acknowledged before the next, so a chunk far smaller than the link allows costs a round trip per few bytes, and what a client sends while the device is notifying heavily arrives seconds late.
> A browser is told nothing of the ATT_MTU, which is why the device says it in the allocation, read once the link is up and its MTU exchanged.

Within that byte stream, each Noise message, handshake or transport, MUST be prefixed with its length as two bytes, big-endian, giving the number of bytes that follow.
A Noise message is at most 65535 bytes, including any authentication tags.

> [!NOTE]
> A two-byte prefix expresses exactly the range a Noise message can occupy, so a receiver cannot be asked to buffer more than the maximum and needs no rule refusing one.
> The prefix also lets a message exceed the negotiated ATT_MTU.

## Several clients at once

A device not in provisioning mode MUST serve a channel to each client connected to it, each independently of the others.

A device in provisioning mode serves one channel at a time, as [PRV](provisioning/overview.md) specifies.
The data a client writes MUST reach only that client's channel, and the data the device sends on a channel MUST reach only that channel's client.
A client connecting, failing its handshake, or leaving MUST NOT end or disturb another client's channel.

The device MUST give each connected client a slot no other connected client holds, and MUST give a client that reads again while connected the slot it already holds.
A client MUST hold its slot for as long as it is connected.
The device MUST NOT open a channel on a slot for a client it was not given to.
A device that ends a channel while its client is still connected MUST end that connection.

A client given no slot MUST tell the operator that the device is serving as many clients as it can.

> [!NOTE]
> Up to eight operators can watch one device at once. Configuring it is exclusive, as [CFG](network/session.md) specifies.
> A slot per client is what keeps one client leaving from reaching another's channel. A host stack may end the notifications of a different subscriber to the same characteristic when a client that is not bonded disconnects, which a device cannot undo and which no characteristic shared between clients would survive.

## The device is a peripheral only

The device MUST act only as a GATT server, and MUST NOT act as a GATT client against the client that connects to it.
The device MUST NOT initiate pairing, and the channel MUST NOT depend on the link being encrypted or the peer being bonded.
Where the host's Bluetooth stack would resolve the connecting client's attributes or initiate pairing by default, it MUST be configured not to, as a prerequisite for running a device.

> [!NOTE]
> All authentication and secrecy come from the handshake above, so an encrypted link and a stored bond add nothing the protocol relies on.
> A stack that resolves the peer's attributes can meet one whose read requires an encrypted link, ask to pair to satisfy it, and drop the link partway through a session that was otherwise working.

## Compression

Above the handshake, the encrypted byte stream MUST carry one zlib stream of [RFC 1950](https://www.rfc-editor.org/rfc/rfc1950) in each direction.

Each direction's compression context MUST be established with the connection and MUST last as long as it.
A context MUST NOT be reset, and MUST NOT be established per stream or per message.

A context MUST NOT use a preset dictionary.

A sender MUST NOT leave a message it has finished writing unreadable by the receiver.
A sender MAY defer flushing while it has more to write.

A receiver that cannot decompress the bytes it receives MUST treat it as a fault in the peer and MUST close the connection.

The receiver MUST report it: a device by logging it, a client by telling the operator that the connection to the device has failed.

A receiver whose transport ends before the compressed stream it carries does MUST close the connection, and MUST NOT treat the exchange as complete.

> [!NOTE]
> Compression is unconditional, so there is nothing to negotiate, nothing to carry in a hello, and no uncompressed path. The marker of [VER](version.md) covers this section, and both ends are at the same marker before a channel exists.
> One context per direction, rather than one per stream or one per message, sees the redundancy that lives across messages rather than within one: every reading a device sends repeats the catalogue names, trait names, units and state strings of the one before it. The cost is that a receiver cannot skip an unknown message without decompressing it, since the context must stay fed, and it has to decompress to learn the type in any case.
> Flushing at each message boundary satisfies the rule above, and deferring lets a burst compress as one run.
> The context is shared by every stream and is unrecoverable once it has diverged, which is why a decompression failure ends the connection rather than the one stream, unlike the message faults of [MSG](messages.md). A conforming peer cannot produce one: the compressed bytes sit inside the Noise transport, so neither corruption on the link nor an observer can reach them.
> A transport that ends mid-stream is a different thing from one whose bytes will not decompress, and is nobody's fault: a client that walks out of range ends a connection exactly that way. It must not read as a complete exchange, since a receiver holds part of a block it can never finish.

## Streams

Above the compression, the byte stream MUST carry [yamux](https://github.com/hashicorp/yamux/blob/master/spec.md), with the client as the yamux client and the device as the yamux server.
Closing one stream MUST leave the other streams and the connection alive.

> [!NOTE]
> Making the client the yamux client puts the two ends' stream identifiers in disjoint spaces, so they cannot collide.

## Messages

The streams above carry application messages, as specified in [MSG](messages.md).

## When the channel closes

A client MUST report a channel that has closed, and SHOULD offer to open it again.

A device MUST, as it starts, end every connection made to it before it started, since it holds a channel for none of them.
It MUST offer the service before it ends them.

A device that stops MUST stop advertising and end every connection before it withdraws the service.

> [!NOTE]
> A channel closes with nothing having gone wrong, when the operator walks out of range or the device restarts, as readily as it closes on a fault.
> An operator is served by knowing the view has stopped either way, and by a way back to it short of reading the code again.
> A connection can outlive the device's own restart, and a client holding one would otherwise wait on a channel nothing answers, with no sign that it has gone.
> A client connected as the service is withdrawn is told the device's attributes have changed, and keeps a record of the device without the service. A connection left over from a device that went away without stopping has seen exactly that, and offering the service before ending it tells the client the service is back.
