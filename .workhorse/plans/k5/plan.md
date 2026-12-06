# Reserve key and version negotiation for the channel handshake

## Tech design

- The handshake stays snow's `Noise_NXpsk0_25519_ChaChaPoly_BLAKE2s`. The post-quantum handshake is L5's.
- The version marker stays 1 and the payload version 1, under the pre-release rule in AGENTS.md, although every fingerprint changes.

### Reserve key

- The key fingerprint also commits to a device reserve key, an SLH-DSA-SHAKE-128s key pair from the root that nothing signs with yet. The QR payload keeps its 35 bytes.
- RustCrypto's `slh-dsa` (0.2.0) has `SigningKey::slh_keygen_internal(sk_seed, sk_prf, pk_seed)`, which is FIPS 205's deterministic generation. Only the device needs it: a client hashes the 32 bytes it is sent and never verifies a signature under this version marker.
- Message 2's payload becomes the KEM key digest followed by the reserve public key, 64 bytes; a provisioning device sends 64 random bytes.

### Version negotiation

- The client writes the marker it connects under as one byte ahead of message 1, and both ends set the Noise prologue to `[marker in use, advertised marker]`; the device puts the marker it advertises second.
- snow mixes the prologue into the handshake hash before the `psk` token, so message 1's tag covers it: a device whose prologue differs fails `read_message` on message 1 and writes nothing.
- The client's marker is the highest it implements, reading the code's payload version, that is not above the advertised one (`version.rs`). With one marker defined that is always 1, so the choice is unit-tested over a synthetic marker table rather than the build's own.
- The device's supported set is `version::markers()`; its advertised marker defaults to `VERSION_MARKER`, and an option on the device command picks a lower one it supports (VER's "MAY be told"), passed to both the advertisement and `accept_responder`.
- A client hearing a marker above any it implements still reads the handle, because markers reading one payload version share the advertisement's layout. `Advertised::matches` stops reporting such a device as unsupported.
- The ProVerif model in `formal/` flattens Noise's HKDF chain into one function per key and drops the nonce, and indexes each fresh name by what tells sessions apart; without both, saturation does not finish. Each query is a model of its own over `channel.pvl`, since grouped queries do not finish either. It checks the construction: secrecy, agreement on the transcript and both markers in each direction, and that a rewritten advertisement cannot push a client implementing the newer marker to the older one, under a classical and a quantum attacker. A copy whose prologue omits the advertised marker loses the downgrade queries, so the model can see the attack the binding stops.

## Checklist

### Formal model (`formal/`)

- [x] Model the handshake, key schedule, two markers, leaks of the token and board ID, and provisioning
- [x] A runner proving each query as its own process under each configuration, against recorded expected results, and a `just formal` recipe
- [x] Record how to get ProVerif: the opam package needs lablgtk, which fails to build on OCaml 5; the source tarball's `./build -nointeract` builds without it

### Reserve key (`key_schedule.rs`, `provisioning.rs`)

- [ ] Add `slh-dsa` to `bliti-core` for the device only (exact x.y.z via `cargo add`); check it stays out of the browser bundle
- [ ] `DeviceReserveKey` holds its 48-byte seed, derived from the root under `bliti device reserve key seed`, with the public key from `slh_keygen_internal` over `SK.seed`, `SK.prf`, `PK.seed` in that order
- [ ] `DeviceKeys` gains it; `fingerprint()` hashes static public key, KEM key digest, then reserve public key; provisioning takes 64 random payload bytes in place of the digest
- [ ] Known-answer tests: the reserve public key for a fixed root, and new fingerprint values in `key_schedule/tests.rs`; a test that the fingerprint changes with the reserve key, alongside the existing static and KEM key ones
- [ ] Pin a FIPS 205 test vector for SLH-DSA-SHAKE-128s key generation, so an upgrade of `slh-dsa` that generated anything else fails before it orphans QR codes
- [ ] `channel/noise.rs`: the responder writes digest then reserve public key as message 2's payload; the initiator takes both for the fingerprint check and fails on any other payload length

### Version negotiation (`version.rs`, `channel/`, `advertisement.rs`)

- [ ] `version.rs`: choosing the marker to connect under from the markers considered and the advertised one; tests over a synthetic table, including an advertised marker above and below every one considered
- [ ] `Handshake::initiator`, `initiator_unauthenticated` and `responder` take the prologue's two markers and set them on the snow builder
- [ ] `initiate` writes the marker byte before message 1; `connect_initiator` and `connect_initiator_unauthenticated` take the advertised marker and choose
- [ ] `accept_responder` reads the marker byte, ends the connection on one the device does not support, and takes the advertised marker from its caller
- [ ] `Advertised::matches`: compare the handle under an advertised marker above those considered; report unsupported only where no considered marker is at or below it
- [ ] Device command: an option for the advertised marker, refused where the device does not support it; thread it to the advertisement, the provisioning name and both session acceptors
- [ ] CLI client and web client pass the marker they read advertised (the local name, or the provisioning name) to `connect_initiator*`
- [ ] `// spec: VER` and `// spec: CHN` where the rules live; rewrite the doc comments that describe two framed messages as the whole handshake

### Tests

- [ ] `channel/noise/tests.rs`: a prologue differing in either marker fails message 1 on the device, and the device writes nothing
- [ ] `channel/stream.rs`: an unsupported marker byte ends the connection; a round trip under the default markers
- [ ] Carry the fingerprint mismatch tests over to the 64-byte payload (static key, KEM digest, reserve key)
- [ ] `advertisement.rs`: a device advertising a higher marker is matched, not reported unsupported
- [ ] Run the touched crates' tests; the Playwright specs stand in a fake client at the message layer and never run the handshake
- [ ] On the prototype device, connect from the browser client and from the provisioning client
