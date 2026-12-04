# Hybrid post-quantum channel handshake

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

## Checklist

- [ ] Confirm clatter builds for `wasm32-unknown-unknown` with `default-features = false` and only the primitives the pattern uses (`use-chacha20poly1305`, `use-blake2`, `use-25519`, `use-rust-crypto-ml-kem`, `getrandom`), and that `ml-kem`, `x25519-dalek` and `curve25519-dalek` dedupe with bliti-core's own; compare the browser bundle against snow's
- [ ] Confirm `ml-kem` 0.3 applies the FIPS 203 encapsulation key checks on decode, or check explicitly, so a bad key fails the handshake (CHN)
- [ ] Replace snow in `channel/noise.rs` with the three-message hybrid handshake; drop the KEM key digest payload, and compute the fingerprint from the received static key and the digest of the received encapsulation key
- [ ] Provisioning mode: generate an ML-KEM-768 key pair at random at each start alongside the X25519 static key (PRV)
- [ ] Drive the third message in the browser client and the device; hellos follow the handshake's completion
- [ ] Clients (browser and provisioning) treat the channel as open, and the device as authenticated, only once the device's first transport message decrypts; the connecting state lasts until then
- [ ] Empty prologue; fail a handshake message that isn't exactly 1232, 3568 or 1120 bytes; the device ends the connection of a client whose handshake fails
- [ ] Pin a full handshake transcript with fixed randomness as a known-answer test
- [ ] Tests: wrong fingerprint fails before the third message; a client without the pre-shared key fails at the first message with no KEM work on the device; a tampered third message fails the handshake on the device; a client whose handshake completes against a second message forged with the device's X25519 private key alone never treats the channel as open

- [ ] Update the doc comments in `key_schedule.rs` and `channel/noise.rs` that describe the digest travelling in the handshake
