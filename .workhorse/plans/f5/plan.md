# F5: the bliti Debian package

Builds to PKG, with PDSK's interim `software` step moved onto the package's layout.

## Following BES's existing setup

Taken from `third-party-builds` and `bestool`, so bliti matches them rather than inventing its own:

- Debs are hand-built: a `DEBIAN/` tree (`control`, maintainer scripts) packed with `dpkg-deb --root-owner-group`. No cargo-deb or debhelper.
- bestool cuts versions with release-plz (`git_tag_name = "v{{ version }}"`) and builds on the `v*` tag push; bliti does the same, the version following `crates/bliti/Cargo.toml`.
- Upload with GitHub OIDC to `arn:aws:iam::143295493206:role/gha-tamanu-tools-upload`, to `s3://bes-ops-tools/bliti/<version>/bliti-aarch64-<version>.deb`, with `actions/attest-build-provenance` on the build.
- BES Tools (`apt-repo.yml` in third-party-builds) collects it on its three-hourly cron or a manual run, repacks to xz, and publishes with deb-s3 into `stable`/`main`, keeping every version. Adding `bliti` to its candidate lists, and the role trusting this repository, are recorded on this card as needing cards of their own.

## Checklist

- [x] Move `services/` to the package's layout: `bliti.service` runs `/usr/bin/bliti`; the bluetoothd drop-in points at `/usr/share/bliti/bluetoothd.conf`; `services/files` lists where each file installs and the service that reads it, read by the package build and the provisioning image.
- [x] Packaging (`packaging/deb/build.sh`, `just deb`): the tree from the `dist`-profile, TPM-enabled arm64 build, `Depends` from PKG plus the linked libraries from `dpkg-shlibdeps` in the build container, `Recommends: tailscale, bestool`, version mapped by `version.sh`.
- [x] Maintainer scripts: daemon-reload; try-restart bliti on every configure (a fresh install over the interim step's files replaces a running binary too); try-restart bluetooth, iwd and journald only where their file was added, changed or removed (preinst records digests in `/run/bliti-package`); stop bliti and `bliti-hostapd@*` on remove; delete `/var/lib/bliti` on purge; nothing called where `/run/systemd/system` is absent. Restarts go through `deb-systemd-invoke`, so an image build's policy-rc.d is honoured.
- [x] `packaging/deb/test.sh` (`just deb-test`): installs in Ubuntu 26.04 for the package's architecture, with a recording `systemctl` for the running-system cases.
- [x] Release workflow on `v*` tags: check the tag against the daemon's version, build, test, attest, upload with `--if-none-match '*'` so a version is never replaced.
- [x] release-plz configuration (`git_only`, `release_always = false`, bliti only) and workflow.
- [x] CI builds and tests the package on every pull request, on an arm64 runner.
- [x] Provisioning image: the medium's `system/` tree laid out as the package does, plus `/etc/bliti/daemon.env`; enable link to `/usr/lib/systemd/system/bliti.service`; the medium's own binary and bluetoothd files at the package's paths too. `provision/test.sh` and the software step's code and tests follow.
- [x] Rewrite `services/README.md` around the package: what it carries, what an installer still provides.
- [x] Record what publishing waits on outside this repository as cards: M5 (BES Tools' collector and key fingerprint), N5 (the upload role) and P5 (the `v*` tag ruleset, the `release` environment and `RELEASE_PLZ_TOKEN`).
- [ ] Check on the prototype: install the deb on the `pi` image, upgrade over it, remove and purge.
