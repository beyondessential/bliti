# Bluetooth off, and the USER button window

Builds BTC and what it changes in CTL, NFO, ADV, CSCR, STAT, VIEW and WEB.

## Design notes

- **One going-away for every reason the device drops its clients.** The power `Controller` already tells every `default` feed, ends every session and drops the connections before carrying an act out. `bluetooth-off` goes through it as a third kind of departure, so the refusal BTC and CTL share (nothing accepted while another act is under way) is the controller's one accepted slot. Unlike a power act, the device is still running afterwards, so the controller clears the slot once a `bluetooth-off` is carried out.
- **The state lives in two files.** Whether Bluetooth is off is kept on the system disk under `/var/lib/bliti`, and the provisioning step `software` removes it, so a reprovisioned device comes back on even where the step `disk` writes nothing. The window is kept beside it under `/var/lib/bliti`, as milliseconds since boot with the kernel's boot id, so it survives a restart of bliti and a window from an earlier boot reads as none. Not under `/run/bliti`: that is the unit's runtime directory, which systemd empties on every stop, a restart included.
- **`bluetooth-window-left` is reported once per press.** Its `at` is the press and its value the full window, so it does not change between presses and is not resent every facts poll. A client counts down against the device's clock, which it reads from the newest `at` on the feed.
- **Advertising is gated, not torn down.** The daemon's advertising loop waits while Bluetooth is off and no window is open, and a session that arrives then is dropped at once.

## Checklist

- [x] Core: `bluetooth`, `bluetooth-acts`, `bluetooth-act` (critical `act`), `bluetooth-accepted` in `messages.rs`, the generator and their tests
- [x] Daemon: the Bluetooth state, its two files, and the window
- [x] Daemon: generalise the controller's going-away to `bluetooth-off`, with the `window-ended` cause and the slot cleared afterwards
- [x] Daemon: the Bluetooth stream, with acts re-sent on change, refusals and logging
- [x] Daemon: `bluetooth` and `bluetooth-window-left` on the `default` feed
- [x] Daemon: gate advertising and sessions, and watch the USER button outside provisioning mode
- [x] Wasm: open a Bluetooth stream and send `bluetooth-act`
- [x] Web app: Bluetooth section on the Power and battery screen, with the turn-off confirmation and the reboot warning
- [x] Web app: the Status screen notice with turn-on and the countdown
- [x] Web app: going away for `bluetooth-off` and `window-ended`, and a reboot while off
- [x] Web app: the Bluetooth tile in the device view
- [x] Web app: the fake device, and end-to-end tests
