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
- [ ] On the prototype, with `/etc/bliti/daemon.env` installed and the service enabled, the daemon starts and a client connects: bluetoothd reads `/usr/share/bliti/bluetoothd.conf` and iwd stays off the hotspot's interface (verifies spec: PKG, CHN)

## Installing, upgrading and removing

- [x] In a system being built, installing, upgrading and removing ask the service manager for nothing (verifies spec: PKG)
- [x] A fresh install enables, starts and masks nothing, and leaves the daemon disabled (verifies spec: PKG)
- [x] A fresh install restarts bluetoothd, iwd and journald, whose files it adds, where they run (verifies spec: PKG)
- [x] An upgrade restarts the daemon where it runs, and no other service where no file of theirs changed (verifies spec: PKG)
- [x] An upgrade changing bluetoothd's file restarts bluetooth.service alone (verifies spec: PKG)
- [x] Removing stops the daemon and its hotspot, restarts the services whose files went, takes the package's files, and leaves `/var/lib/bliti` (verifies spec: PKG)
- [x] Purging deletes `/var/lib/bliti` (verifies spec: PKG)
- [ ] On the prototype, upgrading over a running daemon with a client connected restarts it, and the client reconnects (verifies spec: PKG)
- [ ] Installing the package over a disk the interim `software` step provisioned takes its files over, with nothing left shadowing the package's unit (verifies spec: PDSK)
- [x] A disk whose bliti package is wholly installed reads `software` as done whatever the package's binary and units hold, and running the step again leaves them as they are while still restoring `/etc/bliti/daemon.env` (verifies spec: PDSK)
- [x] A disk whose bliti package is installed but whose record of its files is unreadable reads `software` as unknown, and the step fails without writing (verifies spec: PDSK)

## Cutting a version and the repository

- [ ] A tag whose version is not the daemon's fails the release, saying so, and uploads nothing (verifies spec: PKG)
- [ ] Re-running the release of a version already handed over fails at the upload and leaves the package there as it was (verifies spec: PKG)
- [ ] A tagged version's package carries a build attestation, `gh attestation verify` passes on it (verifies spec: PKG)
- [ ] Once BES Tools collects it, `apt install bliti` from `https://tools.ops.tamanu.io/apt stable main` installs that version on the prototype (verifies spec: PKG)
