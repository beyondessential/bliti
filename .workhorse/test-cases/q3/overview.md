# Bluetooth off, and the USER button window

Scenarios that show a device's Bluetooth can be turned off from the application and back on through the USER button.
Ticked cases are covered by automated tests: the daemon's in `crates/bliti/src/bluetooth/tests.rs`, `crates/bliti/src/power/tests.rs` and `crates/bliti/src/provision/steps/software/tests.rs`, the protocol's in `crates/bliti-core`, and the application's in `crates/bliti-web/app/tests/bluetooth.spec.js`.
The unticked ones are manual-only, each with why beneath it.

## The device

- [x] A device never turned off holds Bluetooth on and lists only `turn-off` (verifies spec: BTC)
- [x] Turning off is kept across a restart of bliti (verifies spec: BTC)
- [x] A press while Bluetooth is on is ignored; a press while off opens a window, and a later press restarts it from that press (verifies spec: BTC)
- [x] A window is kept across a restart of bliti, and one that ran out while bliti was stopped is let go (verifies spec: BTC)
- [x] A window that runs out sends `going-away` with `bluetooth-off` and `window-ended`, and takes the device off the air (verifies spec: BTC)
- [x] Turning off during a window ends the window (verifies spec: BTC)
- [x] Turning on during a window ends the window and holds Bluetooth on (verifies spec: BTC)
- [x] An act not listed is refused at `$['act']` (verifies spec: BTC)
- [x] A Bluetooth act is refused at `$` while a power act is under way, and a power act while Bluetooth is being turned off (verifies spec: BTC, CTL)
- [x] A change the device cannot keep is refused at `$`, and nothing changes (verifies spec: BTC)
- [x] `bluetooth-acts` is sent again on every Bluetooth stream when the acts change (verifies spec: BTC)
- [x] Turning off tells every `default` feed, ends every session, carries no power act out, and leaves the device taking sessions again (verifies spec: BTC, CTL)
- [x] The feed reports `bluetooth`, and `bluetooth-window-left` stamped with the press during a window (verifies spec: NFO)
- [x] `bluetooth-act` carries its act critical, and is refused with a critical member the device does not know (verifies spec: BTC, MSG)
- [x] A low battery still powers off a device whose Bluetooth is off, once turning off has gone away (verifies spec: BTC, LOW)
- [ ] On an Iti, turning off stops it advertising and it cannot be found in a scan (verifies spec: BTC, ADV)
  - Manual: it rests on BlueZ withdrawing the advertisement, which no test here reaches. Whether the device is to be on the air is covered above.
- [ ] On an Iti whose Bluetooth is off, pressing the USER button puts it on the air for ten minutes, and it can be connected to as usual (verifies spec: BTC)
  - Manual: it rests on the board's GPIO line and a real connection. A press opening the window, and the button being read, are covered above.
- [ ] On an Iti whose Bluetooth is off, a reboot or a power cut leaves it off the air, and a restart of bliti during a window keeps it on the air (verifies spec: BTC)
  - Manual: a restart rests on systemd leaving `/var/lib/bliti` alone, a reboot on the kernel naming a new boot, and a power cut on the setting surviving on disk. Each is covered above against files in a temporary directory.
- [x] A window kept in an earlier boot is not held open, and a device that cannot tell which boot it is in keeps no window (verifies spec: BTC)
- [ ] On an Iti whose Bluetooth is off, Tailscale and the network keep working (verifies spec: BTC)
  - Manual: it rests on the real services, which nothing in turning Bluetooth off touches.
- [x] A reprovisioned Iti comes back with Bluetooth on, even where its disk already held the medium's system: the step `software` is not done while a Bluetooth setting is held, and clears it (verifies spec: BTC, PDSK)

## The application

- [x] The Bluetooth section sits between power and battery, opens a Bluetooth stream and closes it on leaving (verifies spec: CSCR)
- [x] The section is left out until the device lists its acts, and where it lists none (verifies spec: CSCR)
- [x] Turning off is confirmed, and the confirmation says every connection ends and how to turn it back on (verifies spec: CSCR)
- [x] Turning on is asked for without a confirmation (verifies spec: CSCR)
- [x] A refusal's reason is shown as the device wrote it, on both screens (verifies spec: CSCR, STAT)
- [x] The reboot confirmation warns that the device goes off the air while its Bluetooth is off (verifies spec: CSCR)
- [x] The Status screen says Bluetooth is off above the rows, counts the window down, and offers turning it on (verifies spec: STAT)
- [x] The notice goes once the device reports Bluetooth on (verifies spec: STAT)
- [x] Turning off accepted says it is under way, does not reconnect, and says the USER button is needed to find the device again (verifies spec: WEB)
- [x] A window that ends says so, and does not reconnect (verifies spec: WEB)
- [x] A reboot while Bluetooth is off does not reconnect, and says the USER button is needed (verifies spec: WEB)
- [x] A `going-away` for an act the application does not know is treated as a power off (verifies spec: CTL)
- [x] The device view shows Bluetooth as a tile, with the window's time left in its reveal (verifies spec: VIEW)
