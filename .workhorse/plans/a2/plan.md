# Gate control behind the device password

Specs: [CPW](../../specs/control/password.md), with the `locked` answer in [CTL](../../specs/control/power.md), [TMU](../../specs/control/tamanu.md), [TSC](../../specs/control/tailscale.md), [CRV](../../specs/battery/curve.md) and [CFG](../../specs/network/session.md), withheld secrets in [NET](../../specs/network/overview.md) and [WLAN](../../specs/network/wireless.md), the `control-protection` fact in [NFO](../../specs/device-info.md), the app-wide prompt rules in [WEB](../../specs/web-app.md), the prompts in [CSCR](../../specs/control/screen.md), [NSCR](../../specs/network/screen.md) and [NSET](../../specs/network/setup.md), [VIEW](../../specs/device-view.md), and [SEC](../../specs/security.md). Mockup: `.workhorse/design/mockups/a2/password-prompt.html`.

Ported onto main after main moved on by several hundred commits (control became power, the network session split, Tamanu, Tailscale and battery curve streams arrived, and the web app gained the Wi-Fi, Share and Setup screens). The gate now covers every change to a device, not just power acts and proposals. The pre-port branch is kept locally as `a2-pre-update`.

## Approach

### Checking the password

The daemon runs as root (`services/bliti.service`), so it can authenticate the control account through PAM under a service of its own (`/etc/pam.d/bliti`).
PAM rather than reading the shadow file is what lets the OS's own failure policy (faillock, faildelay) govern repeated attempts, which CPW leaves to the OS.
A PAM conversation can block (faildelay alone is a couple of seconds on a wrong password), so run it off the async runtime.
PAM through `pam-client`, behind a default-on `pam` feature (like `tpm`): building it needs libpam0g-dev and libclang-dev, and a build without it reports control as failed wherever the account has a password.

CPW's open/protected/failed needs checking without trying a password. Open: no such account, shadow password field empty, `!`/`*`-locked, or account expired. Failed (control locked, fact `broken`): shadow unreadable, or PAM erroring for anything other than a bad password (missing service, `PAM_SYSTEM_ERR` and the like). PAM's own refusals of a right password (faillock, expired password) are answered as a wrong one.

### The control account

`--control-account <name>` on `bliti daemon`, alongside `--network` and `--network-backend` (CPW names it).
With none, the first regular user: lowest UID within `UID_MIN`..`UID_MAX` from `/etc/login.defs` (1000..60000 on Debian and Ubuntu).

### Channel state

The channel holds an `unlocked` flag, set by the unlock stream only when control was protected at the time, and read by every stream that serves a gated request. It never clears for the channel's life (CPW).
Open, protected or failed is re-evaluated on every `unlock` and every gated request, not cached on the channel.
On setting the flag, every configuration session open on the channel re-sends `configuration` with secrets in full (CFG).

### Wire

- `unlock { password }` on a new stream role; answers `unlocked`, or `cannot-act` with act `unlock` (at `$['password']` for a wrong password, `$` for failed), retryable on the same stream.
- `locked` alone answers a gated request on a channel not unlocked, before anything else of the request is read: `act` (CTL), `tamanu-act` (TMU), `tailscale-act` sign-in, turn-on, turn-off and log-out (TSC; netcheck and ping are not gated), the curve's `load` and `reset` (CRV), and a proposal (CFG), `locked` coming before `busy`.
- The local battery-curve socket (`bliti battery-curve`) is not gated: it is root-only on the device itself.
- Provisioning mode is not gated: it serves only its own stream.
- Secrets (`passphrase` of psk/sae/psk-sae, enterprise `password`, `client-key`, `client-key-passphrase`) serialise as `null` on a locked channel; a proposal carrying `null` for one is answered `cannot-configure` at that member. The hotspot passphrase is always sent.
- `control-protection` fact, `password`, `open`, or `broken` with a reason, sampled with the other facts.

### Web app

- The fact drives whether to ask; a `locked` answer also asks, which covers a fact not yet received.
- One shared unlock helper (WEB): asks in place, carries on unless cancelled, never asks again once unlocked. One unlocked flag per connection, dropped on disconnect. The password lives only in the prompt's component state, cleared on answer, cancel or disconnect; the field is `autocomplete="off"`.
- Within a confirmation where the act has one (power acts, Tamanu restart, Tailscale log-out and the like); otherwise beneath the control, with a go-ahead button and Cancel, reverting the control on cancel (Tailscale turn on/off, curve load and reset, Setup's steps).
- Network: the field sits beside Apply; on `locked`, back to the stage with the edits.
- Setup's screens build their proposal from what the device holds, so after unlocking they rebuild it from the re-sent `configuration` before proposing. The cable screen proposes on its own, so it asks under its own heading with a "Use the cable" button.
- Withheld secrets: hidden with a Show button that unlocks in place, filled from the re-sent `configuration`; Apply never sends a `null` secret.
- VIEW: no tile for `control-protection`.
- Open control: a notice on the Power and battery screen.
- Fake device: protected, any password unlocks, secrets withheld until unlocked.

### Trade-offs recorded from the working doc

- A BES-signed, self-expiring ticket was dropped as too complicated (issuance, signing key, key rotation in the image, a forward-only device clock).
- Username-and-password, a bliti group, root's password, a bliti-specific lockout, keeping the password for the tab's life, asking on opening Network settings, and a signal-strength floor were all considered and not chosen. The working doc has the reasons.
- Asking on Apply rather than on opening Network settings means someone without the password can hold the single configuration session busy.
- Network secrets were open to any token holder; they are now withheld until unlocked, since a photo of the sticker does not show presence. The hotspot passphrase stays open because it is meant to be handed out.
- Control fails closed when the device cannot check; disabling the control account opens control (SEC records it).
- Whether a channel opened through a C1 debug volume needs the password is C1's to decide (filed there).

## Build

- [x] Control account resolution: daemon option, defaulting to the first regular user
- [x] Protected/open/failed check (account exists, shadow entry usable, check errors fail closed)
- [x] PAM authentication off the async runtime, behind the default-on `pam` feature
- [x] Channel unlocked flag, and the `unlock` stream answering `unlocked` / `cannot-act`, retryable, logged without the password
- [x] `locked` on power, Tamanu, Tailscale's changes, the curve's load and reset, and proposals; logged
- [x] Withhold network secrets as `null` on a locked channel; re-send `configuration` on unlock; refuse `null` secrets in proposals
- [x] `control-protection` fact, including `broken`
- [x] CLI: `bliti configure --unlock` asks for the password at the terminal
- [x] Device tests: messages round-trip, the gate, the session's unlock stream across streams and channels, `locked` on each gated stream, withheld secrets
- [x] Packaging: `services/bliti.pam` installed by the provisioning image, PAM headers and libclang in CI and the device build container, README and services notes
- [x] Web: client `unlock` call and per-connection unlocked state, shared ask-in-place helper
- [x] Web: power, Tamanu, Tailscale and curve controls ask in place
- [x] Web: Apply, Setup and Share ask in place; withheld secrets hidden with Show-to-unlock
- [x] Web: no `control-protection` tile; open-control notice on the Power and battery screen
- [x] Web: fake device protected and withholding secrets
- [x] Playwright tests against the fake client
