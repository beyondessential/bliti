# Gate control behind the device password

## Device

- [x] With a password set, `unlock` with the right password is answered `unlocked`, and with a wrong one `refused` with a reason (verifies spec: CPW)
- [x] After `refused`, a second `unlock` on the same stream with the right password is answered `unlocked` (verifies spec: CPW)
- [ ] Every `unlock` is logged with its outcome and the client's name and version, and the password appears nowhere in the log (verifies spec: CPW)
- [x] On a locked channel, `act` is answered `locked` and nothing is carried out; the act is logged as locked (verifies spec: CTL, CPW)
- [x] On a locked channel, a proposal is answered `locked` with no `state` after it, and `wps` is answered `locked` alone, with no `configuration` before it (verifies spec: CFG, CPW)
- [x] On a locked channel, `configuration` carries every wireless `passphrase`, enterprise `password`, `client-key` and `client-key-passphrase` as `null`, and the hotspot passphrase in full (verifies spec: NET)
- [x] Unlocking with a configuration session open makes the device send `configuration` again with the secrets in full (verifies spec: CFG)
- [x] A proposal on an unlocked channel carrying `null` for a secret is answered `invalid` at that member (verifies spec: NET)
- [x] On a locked channel, `control`, `configure`, `scan`, `survey` and `discard` are served as usual (verifies spec: CPW)
- [ ] With no account named in configuration, the first regular user's password unlocks the channel (verifies spec: CPW)
- [x] Control is open, `control-protection` is `open`, and acts and proposals go ahead on a channel that never unlocked, for each of: a configured account that does not exist, no password set, an empty password, a locked account, an expired account (verifies spec: CPW, NFO)
- [ ] With the shadow file unreadable or the PAM service missing: `control-protection` is `broken` with a reason, `unlock` is `refused` with a reason, and acts are answered `locked` (verifies spec: CPW, NFO)
- [x] `unlock` while control is open is answered `unlocked`; after a password is set, that channel's next act is answered `locked` (verifies spec: CPW)
- [x] A proposal applied while control was open, then `confirm` after a password is set, is answered `locked` (verifies spec: CFG, CPW)
- [x] Setting a password while a channel is acting under open control: its next act is answered `locked` (verifies spec: CPW)
- [x] Changing the password while a channel is unlocked: that channel keeps control; a new channel needs the new password (verifies spec: CPW)
- [ ] Once the OS's failure policy (e.g. faillock) locks the account, even the right password is refused (verifies spec: CPW)
- [ ] `control-protection` is re-sent as soon as it changes from `open` to `password` when a password is set over SSH (verifies spec: CPW, NFO)

## Web application

- [x] With control protected, power off on a fresh connection shows the password field in the confirmation, and goes ahead once it is right with no second confirmation (verifies spec: CSCR)
- [x] A wrong password keeps the confirmation open with the device's reason, and a right second attempt goes ahead (verifies spec: CSCR)
- [x] After one unlock, a second act and an Apply on the same connection are not asked for the password (verifies spec: CSCR, NSCR)
- [x] Reconnecting, including after a restart the operator asked for, asks for the password again (verifies spec: CSCR)
- [x] Opening Network settings, scanning and editing need no password; Apply and WPS ask for it in the session bar, keeping the edits (verifies spec: NSCR)
- [x] An act answered `locked` reopens its confirmation with the password field; a proposal answered `locked` returns to editing with the edits and asks in the session bar (verifies spec: CSCR, NSCR)
- [x] Cancelling while the device is checking the password does not carry out the act (verifies spec: WEB, CSCR)
- [x] On a locked connection, a Wi-Fi passphrase shows as hidden with Show; Show asks for the device password in place and then reveals it, and every other secret shows without asking (verifies spec: NSCR, WEB)
- [x] Editing one network then applying after unlocking keeps every untouched secret as it was on the device (verifies spec: NSCR)
- [x] The hotspot passphrase and join code show on the Info screen without the password (verifies spec: NET, VIEW)
- [x] The device view shows no tile for `control-protection` (verifies spec: VIEW)
- [x] With control open, the Control screen says control is not password-protected, and acts and Apply never ask for a password (verifies spec: CSCR)
- [x] The field is labelled "Device password", no account name is shown, and the browser does not offer to save it (verifies spec: WEB)
- [x] No password is left in local, session or IndexedDB storage after it has been used, cancelled, or the connection dropped (verifies spec: WEB)
