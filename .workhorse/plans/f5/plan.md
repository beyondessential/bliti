# F5: the bliti Debian package

Builds to PKG, with PDSK's interim `software` step moved onto the package's layout.

## Following BES's existing setup

Taken from `third-party-builds` and `bestool`, so bliti matches them rather than inventing its own:

- Debs are hand-built: a `DEBIAN/` tree (`control`, maintainer scripts) packed with `dpkg-deb --root-owner-group`. No cargo-deb or debhelper.
- bestool cuts versions with release-plz (`git_tag_name = "v{{ version }}"`) and builds on the `v*` tag push; bliti does the same, the version following `crates/bliti/Cargo.toml`.
- Upload with GitHub OIDC to `arn:aws:iam::143295493206:role/gha-tamanu-tools-upload`, to `s3://bes-ops-tools/bliti/<version>/bliti-aarch64-<version>.deb`, with `actions/attest-build-provenance` on the build.
- BES Tools (`apt-repo.yml` in third-party-builds) collects it on its three-hourly cron or a manual run, repacks to xz, and publishes with deb-s3 into `stable`/`main`, keeping every version. Adding `bliti` to its candidate lists, and the role trusting this repository, are recorded on this card as needing cards of their own.

## Checklist

- [ ] Move `services/` to the package's layout: `bliti.service` runs `/usr/bin/bliti`; the bluetoothd drop-in points at `/usr/share/bliti/bluetoothd.conf`; update each file's install-path comment.
- [ ] Packaging script (a `just deb` recipe beside `build-device`) assembling the tree from the `dist`-profile, TPM-enabled arm64 build, with `Depends` from PKG plus the linked libraries (dbus, tpm2-tss) worked out from the binary, and `Recommends: tailscale, bestool`.
- [ ] Maintainer scripts: daemon-reload; try-restart bliti on upgrade; try-restart bluetooth, iwd and journald only where their bliti file was added, changed or removed (compare against what was installed before); stop bliti and `bliti-hostapd@*` on remove; delete `/var/lib/bliti` on purge; nothing started or restarted where systemd is not running (image build, chroot).
- [ ] Release workflow on `v*` tags: check the tag against the daemon's version, build, attest, refuse to overwrite an existing S3 object, upload.
- [ ] release-plz configuration for the `bliti` crate.
- [ ] CI builds the package on every pull request (not uploaded), so packaging breaks show before a tag.
- [ ] Provisioning image: lay the medium's `system/` tree out as the package does, plus `/etc/bliti/daemon.env`; enable link to `/usr/lib/systemd/system/bliti.service`; the medium's own binary may move to `/usr/bin` too. Update `provision/test.sh` and the software step's code (PDSK).
- [ ] Rewrite `services/README.md` around the package: what it carries, what an installer still provides.
- [ ] Check on the prototype: install the deb on the `pi` image, upgrade over it, remove and purge.
