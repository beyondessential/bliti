# Hybrid post-quantum channel handshake

## Parked until 2026-12-12

Implementation stopped at the first step: the library choice below needs re-evaluating.

- clatter 3.0, which the notes below assume (`ml-kem` 0.3, `x25519-dalek` 3), exists only on clatter's main branch. The released 2.3.0 has the same hybrid handshake code, but its bundled X25519 and ML-KEM use `x25519-dalek` 2 and `ml-kem` 0.2.
- clatter is a single-maintainer, unaudited project. Its 3.0.0 milestone waits on handshake builders (#21), `rand` 0.10 (#22, merged but open) and #27, which drops the unused responder KEM key from hybrid patterns and so changes their wire bytes (PR #28, open since June). The maintainer said in late August a resolution was weeks away; there has been no push since 2026-08-30.
- snow is audited and more widely maintained, but has no ML-KEM: its only KEM support is the HFS extension over pre-standard Kyber-1024, which carries no static KEM key.
- Commit `ac867a0d` holds a half-done start that does not build: clatter 2.3.0 added to `bliti-core` without its bundled X25519 and ML-KEM, `DeviceKemKey` holding its seed, and `DeviceKeys::provisioning` taking a random KEM seed. The two key changes stand under any choice; the clatter dependency does not.

To weigh on resuming:

- clatter's state: whether 3.0 has shipped, and whether #27 landed and in what form.
- clatter 2.3.0 with its bundled crypto (a second `ml-kem` in the bundle), or with `Dh`/`Kem` implementations over bliti's own `curve25519-dalek` 5 and `ml-kem` 0.3 (about 60 lines of adapter, and `ml-kem`'s `hazmat` deterministic encapsulate fed fresh randomness).
- snow for the X25519 half with the KEM exchanges and their mixing done by bliti, against a library bliti does not control.
- Whether the spec takes #28's shape, with the device's `e` carrying only X25519 after `ekem`.

## Tech design


- The handshake moves from snow to clatter, which implements the KEM tokens of Post-Quantum Noise and a hybrid handshake mixing DH and KEM results into one symmetric state.
  The pattern is `noise_hybrid_nx().add_psks(&[0], "hybridNXpsk0")`; clatter ships only a `psk2` variant ready-made.
  Assert the protocol name clatter derives equals CHN's, `Noise_hybridNXpsk0_25519+MLKEM768_ChaChaPoly_BLAKE2s`.
- clatter over snow, X-Wing and a combiner of our own: it fits KEY unchanged (an X25519 static key plus an ML-KEM-768 seed), so printed QR codes stay valid, and it adds no crypto of our own.
  It has no audit, where snow has one; the pinned transcript below is the guard against a silent change on upgrade.
- Hybrid over pure ML-KEM: the session keys hold while either X25519 or ML-KEM-768 holds, including a flaw in the `ml-kem` crate, at the cost of one dependency and 32-byte keys.
- Device keys go into clatter's `KeyPair` directly: the X25519 static key from KEY, and for ML-KEM the 64-byte seed `d ‖ z` as the secret (clatter stores `dk.to_bytes()`, which is the seed in `ml-kem` 0.3) with the encapsulation key FIPS 203 generates from it as the public half.
- The version marker stays 1 and the payload version is unchanged, under the pre-release rule in AGENTS.md.
- Handshake size grows to about 5.8 KB across three messages (1232, 3568 and 1120 bytes), each well under the 65535-byte frame.
  The device's `e` carries an ephemeral encapsulation key nothing encapsulates to, 1184 bytes, because a hybrid `e` always carries both keys; dropping it would mean a pattern of our own.
- The open-on-proof rule of CHN lives in `connect_initiator` and `connect_initiator_unauthenticated` (`channel/stream.rs`): after sending the third message they read and decrypt the device's first transport message and seed the `NoiseStream`'s `read_plain` buffer with its plaintext, so nothing above them sees a channel until the device has proven its KEM key.
  The web `Channel::connect` and the CLI's `connect` already resolve only once those return, so WEB's and PWEB's "connecting" lasts until the proof without further change.
  This relies on the device sending without being prompted, which MSG's hello already requires of it.
- The device must now hold its KEM key, not just its digest: `DeviceKeys.kem_key_digest` becomes the device KEM key, kept as its 64-byte seed so `DeviceKeys` stays `Clone` and `Eq`, with `digest()` and the encapsulation key derived from it.
- clatter checks its classic patterns against snow's and cacophony's vectors but has none for hybrid patterns, so bliti's own pinned transcript is the only check on the wire bytes.
- `ml-kem`'s `EncapsulationKey::new`, which clatter calls before encapsulating, rejects a key that fails validation on decode; a test with a non-canonical key confirms that is the FIPS 203 modulus check.
- A failed session already ends the client's connection on the normal device (`device/sessions.rs`); the provisioning daemon needs checking.

## Checklist

### Dependencies

- [ ] Replace `snow` with `clatter` in `crates/bliti-core/Cargo.toml`: `default-features = false`, with `alloc`, `getrandom`, `use-25519`, `use-rust-crypto-ml-kem`, `use-chacha20poly1305` and `use-blake2` (exact x.y.z via `cargo add`); rewrite the comment above it
- [ ] Check `cargo tree -d` for duplicate `ml-kem`, `x25519-dalek`/`curve25519-dalek`, `rand_core` and `getrandom` versions against bliti-core's own, and align them
- [ ] `just build`, then compare the browser bundle's compressed size against main's

### Keys (`key_schedule.rs`, `provisioning.rs`)

- [ ] `DeviceKemKey` holds its seed; add `Clone`/`Eq`, and an accessor giving clatter its key pair (encapsulation key as public, seed as secret)
- [ ] `DeviceKeys.kem_key_digest` → `kem_key: DeviceKemKey`; `fingerprint()` takes the digest from it; update `Root::device_keys` and every construction site
- [ ] `DeviceKeys::provisioning` takes a random 64-byte KEM seed in place of random digest bytes; `provision/daemon.rs` passes one
- [ ] Rewrite the `DeviceKemKey` doc comment, which says nothing is encapsulated to the key yet, and the `KemKeyDigest` and `DevicePublicKey` comments that say they travel in the handshake

### Handshake (`channel/noise.rs`)

- [ ] Build `HybridHandshake<X25519, MlKem768, MlKem768, ChaChaPoly, Blake2s>` from `noise_hybrid_nx().add_psks(&[0], "hybridNXpsk0")` with an empty prologue; push the pre-shared key
- [ ] `NOISE_PARAMS` becomes `Noise_hybridNXpsk0_25519+MLKEM768_ChaChaPoly_BLAKE2s`, asserted equal to clatter's `get_name()`
- [ ] Responder takes the device static key and the device KEM key; initiator takes the fingerprint or none
- [ ] Every handshake message carries an empty payload; a received one that carries a payload fails
- [ ] Check each received handshake message's length against 1232, 3568 or 1120 before handing it to clatter
- [ ] On reading the second message, compute the fingerprint from `get_remote_static()`'s X25519 key and the digest of its encapsulation key; mismatch fails before the third message is written
- [ ] `Transport` wraps clatter's transport state; keep `MAX_PLAINTEXT` and the per-message tag
- [ ] Rewrite the module and type doc comments for three messages and the KEM authentication, with `// spec: CHN` where the rules live

### Driving it (`channel/stream.rs`, device and clients)

- [ ] `initiate`: write message 1, read 2, write 3, then read and decrypt the device's first transport message into the new `NoiseStream`'s read buffer before returning
- [ ] `accept_responder`: read 1, write 2, read 3
- [ ] Rewrite the doc comments that say the handshake reads exactly two framed messages
- [ ] Confirm the normal and provisioning device conversations both send their hello without waiting on the client, or the client would wait forever on the proof
- [ ] Provisioning daemon: end the connection of a client whose session fails at the handshake, as `device/sessions.rs` already does

### Tests

- [ ] `channel/noise/tests.rs`: replace the `NXpsk0` name assertion; carry over the fingerprint mismatch tests (static key, KEM key) to the new shape
- [ ] Known-answer test: a full handshake under fixed randomness (clatter's `HybridHandshakeCore` with a seeded RNG) pinned to its three message bytes and the first transport message
- [ ] A client without the pre-shared key fails at the first message, and the device writes nothing
- [ ] A tampered third message fails the handshake on the device
- [ ] A forged second message built with the device's X25519 private key and its public KEM key, but not its KEM private key, lets the client's handshake finish yet `connect_initiator` never returns a stream
- [ ] A handshake message of the wrong length fails; a non-canonical encapsulation key in the second message fails the client before it encapsulates
- [ ] `channel/stream.rs` and `provisioning/tests.rs` round trips: the responder side sends a transport message so the initiator returns
- [ ] Run the touched crates' tests; the Playwright specs stand in a fake client at the message layer and never run the handshake, so none is touched by this
- [ ] On the prototype device, connect from the browser client and from the provisioning client, and confirm both reach the Status screen and a provisioning stream respectively

