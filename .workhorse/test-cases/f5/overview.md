# F5 test cases

Automated cases run in `packaging/deb/test.sh` (`just deb-test`, and CI's Debian package job), which installs the package in Ubuntu 26.04 for its own architecture, standing in a recording `systemctl` for a running system.

## The package

- [x] It is named `bliti`, for `arm64` alone (verifies spec: PKG)
- [x] It installs and is wholly installed on Ubuntu 26.04, the `pi` image's suite (verifies spec: PKG)
- [x] The daemon reports its version with no build tag, and the package's version is the daemon's (verifies spec: PKG)
- [x] A release keeps its version, a pre-release is written with `~` and sorts before its release, and a version with a build tag is refused (verifies spec: PKG)
- [ ] The daemon in the package derives a board's secret from its TPM on a board that has one, as a development build does (verifies spec: PKG, BID)

## What it installs and depends on

- [x] Each file is installed at its path with its mode (verifies spec: PKG)
- [x] No conffile, nothing under `/etc`, and no provisioning mode unit (verifies spec: PKG)
- [x] Depends on bluez, iwd, hostapd, wireless-regdb, systemd, systemd-resolved 258 or later, and the libraries the daemon links (verifies spec: PKG)
- [x] Recommends tailscale and bestool, and depends on neither (verifies spec: PKG)
- [x] Every program an installed unit or drop-in starts is installed and executable, and the configuration file bluetoothd's drop-in points it at is installed (verifies spec: PKG)
- [x] The daemon's unit passes it `$BLITI_DAEMON_ARGS`, which `services/bliti-daemon.env` sets (verifies spec: PKG)
- [ ] On the prototype, with `/etc/bliti/daemon.env` installed and the service enabled, the daemon starts and a client connects: bluetoothd reads `/usr/share/bliti/bluetoothd.conf` and iwd stays off the hotspot's interface (verifies spec: PKG, CHN)

## Installing, upgrading and removing

- [x] In a system being built, installing, removing, installing again and upgrading over a changed file ask the service manager for nothing (verifies spec: PKG)
- [x] A fresh install enables, starts and masks nothing, and leaves the daemon disabled (verifies spec: PKG)
- [x] Installing, upgrading and removing name no enable, disable, mask, unmask, start, restart or reenable anywhere in a call, `--now enable` included (verifies spec: PKG)
- [x] A fresh install restarts bluetoothd, iwd and journald, whose files it adds, where they run (verifies spec: PKG)
- [x] An upgrade restarts the daemon where it runs, and no other service where no file of theirs changed (verifies spec: PKG)
- [x] An upgrade changing each watched file in turn restarts that file's service and no other watched service (verifies spec: PKG)
- [x] Removing stops the daemon and its hotspot, restarts the services whose files went, takes the package's files, and leaves `/var/lib/bliti` (verifies spec: PKG)
- [x] Purging deletes `/var/lib/bliti` (verifies spec: PKG)
- [x] Where the restarts fail, an upgrade still installs and leaves the package configured, a removal whose stop and restarts fail still removes the package's files, and a purge after it still purges (verifies spec: PKG)
- [ ] On the prototype, upgrading over a running daemon with a client connected restarts it, and the client reconnects (verifies spec: PKG)
- [ ] Installing the package over a disk the interim `software` step provisioned takes its files over, with nothing left shadowing the package's unit (verifies spec: PDSK)
- [x] A disk whose bliti package is wholly installed reads `software` as done whatever the package's binary and units hold, and running the step again leaves them as they are while still restoring `/etc/bliti/daemon.env` (verifies spec: PDSK)
- [x] A disk whose bliti package is installed but whose record of its files is unreadable reads `software` as unknown, and the step fails without writing (verifies spec: PDSK)

## Cutting a version and the repository

- [ ] A tag whose version is not the daemon's fails the release, saying so, and uploads nothing (verifies spec: PKG)
- [ ] A `v*` tag naming a commit off `main` publishes nothing (verifies spec: PKG)
- [ ] Only release-plz or an administrator can create a `v*` tag, which the tag ruleset enforces, and the upload runs only in the `release` environment (verifies spec: PKG)
- [ ] A pre-release uploads under the package's version, `0.2.0~rc.1` for `v0.2.0-rc.1` (verifies spec: PKG)
- [ ] The installer checks the signing key's fingerprint before trusting it (verifies spec: PKG)
- [ ] Re-running the release of a version already handed over fails at the upload and leaves the package there as it was (verifies spec: PKG)
- [ ] A tagged version's package carries a build attestation, `gh attestation verify` passes on it (verifies spec: PKG)
- [ ] Once BES Tools collects it, `apt install bliti` from `https://tools.ops.tamanu.io/apt stable main` installs that version on the prototype (verifies spec: PKG)
