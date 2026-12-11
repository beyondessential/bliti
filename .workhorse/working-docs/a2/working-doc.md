---
status: draft
---

# Gate sensitive actions behind authentication mechanisms

Protect control actions behind the password of an operating-system account on the device, in addition to the presence token.

## Threats

The presence token is the only credential today, and a photograph of the QR code yields it (SEC).
Anyone who can open a session can power a device off or re-network it.

The gate is aimed at two attackers:

- **Photo, used later.** Someone captures the QR code and acts from BLE range at another time, out of sight.
- **Overreaching staff.** People with a legitimate reason to be at the device and read its status, who should not be able to control it.

Someone at the device with a phone can usually pull its plug too, so defending against presence in the moment is not the aim.
Stealthy network changes are the most damaging case: quieter than unplugging, and durable once confirmed.

Neither attacker knows the device's admin password, which is what the gate rests on.

## Behaviour

- Everything on the Control screen is gated: the power acts (restart, reboot, power off) and network configuration.
  Reading status is not.
- Control needs the presence token **and** the password of the image's login user: the account admins already log in and sudo with. Neither alone is enough.
- That account is named in bliti's configuration. Where none is named, it is the first regular user, the account an image creates.
- The operator enters only a password, not a username: the account is fixed for the device.
- The device checks the password through the OS's own authentication, so the OS's policies apply to it, including any limit on repeated failures. bliti adds no guessing defence of its own.
- The password is sent inside the channel, which is encrypted and authenticates the device (CHN), so a listener on the link never sees it.
- The client presents the password once per channel. The control stream and the configuration session both honour a channel that has presented the right password.
- A connection that has presented the right password keeps control until it closes, even if the password changes meanwhile. The next connection needs the new one.
- The Control screen looks the same whether or not the connection is unlocked. The password is asked for on first use, then the app carries on with what was asked once it is accepted. A wrong password says so and lets the operator try again.
  - For a power act, the password field sits in the act's existing confirmation, so it is one step, not two.
  - For network configuration, opening the session, reading the configuration, scanning and editing stay open. The password is asked for in the session bar on the first Apply, or on starting WPS, which is also a proposal.
  - See the control password prompt mockup (`.workhorse/design/mockups/a2/password-prompt.html`).
- The web app does not store the password. It asks once per channel, so a reconnect, including after a restart the operator asked for, asks again.
- Changing the account's password changes what unlocks control, with nothing else to update. That is how access is withdrawn.
- Where the account does not exist, or has no usable password (locked, or never set), control is open to anyone holding the presence token, as it is without this card. The device tells the client whether control needs a password, so the app asks only when it does.
- Whether the password differs between devices is for imaging to decide, not bliti. If a fleet shares one, learning it at one device unlocks control on all of them; SEC records this where its guarantees stop.
- The device logs every act asked for alongside the client `name` and `version` it already logs (CTL). With one fixed account, the log cannot say which person asked.

## Implementation options

### Checking the password

The daemon runs as root (`services/bliti.service`), so it can authenticate an account through PAM under a service of its own.
Going through PAM rather than reading the shadow file directly is what lets the OS's own policy (faillock or similar) govern failures, as decided.
The image then needs a PAM service file for bliti, listed alongside the other device-side files in `services/`.

### Where the password is presented

Once per channel, as the ticket was going to be: the client sends it on its own stream after the handshake, and the device records that the channel is authorised.

- Rejected: on each gated stream. Sends the password twice and spreads authorisation across two protocols.
- Rejected: in the handshake payload. Mixes authorisation into the channel layer, which is otherwise the same whether or not anything is gated.

## Trade-offs

- **OS account password.** Chosen. The admin already knows it, it needs no new secret or infrastructure, works with both ends offline, and is withdrawn by changing it. Costs: no access that lapses on its own (a day visitor keeps it until the admin changes the password), and with one fixed account the log cannot name a person.
- **BES-signed ticket.** Ruled out as too complicated. A bearer ticket signed by BES, valid on every device for up to a week, would have given self-expiring access. It needed issuance tooling, a signing key, a public key shipped and rotated in the image, and a device time that only moves forward, since a Pi has no clock that runs while it is off.
- **Physical presence (button, or a window after power-on).** Ruled out. The devices have no button, and staff are physically present, so this does nothing against the overreaching-staff threat. A power-on window also makes the operator cause the disruption the gate exists to prevent.
- **Static global passphrase.** Ruled out. It is a fleet-wide secret, which breaks SEC's "compromising one device tells nothing about another". Staff learn it, staff leave, and rotating it needs a fleet update.
- **Second token derived from the root, printed on a site-held sheet.** Ruled out. It derives from the board, so it can never change, and anyone who once saw it keeps access.
- **Operator-set PIN on first use.** Ruled out. The site becomes the authority, and it adds device state that cannot be rebuilt from the board.
- **root's password.** Not chosen. Ubuntu leaves root locked, so an admin would have to set a password they do not otherwise use.
- **Signal-strength floor or quieter radio on control.** Dropped. Only a speed bump against someone with better radio hardware, nothing against overreaching staff, and it refuses real operators whose phones are weak or whose devices sit in cabinets and ceilings. On the v4 prototype, advertising power cannot be set through BlueZ, though a connected client's RSSI can be read.
- **Control locked while the account is missing or has no usable password.** Not chosen. Control stays open instead, at the risk that a device shipped without a password, or with a mistyped account name, is unprotected without anyone noticing.
- **Asking for the password on opening Network settings.** Not chosen in favour of asking on the first Apply. The cost: someone without the password can still open the single configuration session and hold it, so anyone else is told the device is busy until they leave.
- **A password banner on a locked Control screen.** Not chosen in favour of asking on first use, which leaves the screen as it is for an operator who only came to look.
- **Username and password of any sudo user, or of a bliti group.** Not chosen. Would let the log name who asked, at the cost of typing a username.
- **A growing delay or lockout specific to bliti.** Not chosen. The OS's own policy governs failures.
- **The web app keeping the password for the tab's life.** Not chosen. It is asked once per channel and never stored.

## Open questions

- [x] Ticket or password? OS account password; tickets are too complicated.
- [x] Whose password? One fixed account; the operator types only a password.
- [x] Guessing defence? The OS's own policy.
- [x] How long the web app keeps it? Not stored; asked once per channel.
- [x] What an operator without the password sees? The Control screen as usual; the password is asked for on first use.
- [x] When is the password asked for network configuration? On the first Apply (or WPS), not on opening Network settings.
- [x] Does the prompt name the account? No: it asks for the "Device password", and the device does not send the account name.
- [x] What if the configured account does not exist? Control is open, as for an account without a password.
- [x] Does a password change end an unlocked connection's control? No, it keeps it until it closes.
- [x] Which account? The image's login user, the one admins already sudo with.
- [x] Is the password the same on every device? Imaging's call; SEC notes the consequence of a shared one.
- [x] What happens when the account has no usable password? Control is open, as without this card, and the device says so.
- [x] How does the device tell which account is the image's login user? Named in bliti's configuration, defaulting to the first regular user.
- [x] Does a channel opened through a C1 debug volume still need the password? Left to C1, filed there as an issue.
- [x] A signal-strength floor on control? Dropped.

## Related cards

- **A1, advertise only in a window after power-on.** Gates *discovery* behind a power cycle, which blunts the photo-used-later threat. It does nothing against overreaching staff, who can power-cycle. A1 limits who can reach a device, A2 limits who can change it. Neither makes the other redundant.
- **B1, wake a quiet device with a targeted beacon.** Reopens A1's window from the presence token alone, which hands the photo-used-later attacker their reach back. That is acceptable only because A2 still gates control.
- **C1, debug mode from a removable volume.** A way to *reach* a device without its sticker, including for provisioning. Whether a channel opened through the volume still needs the password is C1's to decide, and is filed on it: requiring it keeps C1 from being a way round the gate, but a factory jig would then need to know each device's password.
- **V1, detect a drifted device clock.** No longer coupled to A2: with tickets gone, nothing in A2 depends on the device's time.

## Testing notes
