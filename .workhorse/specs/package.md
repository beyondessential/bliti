---
id: PKG
---

# The bliti package

Applies to the Debian package `bliti` that a Tamanu Iti installs bliti's daemon from: what it carries and declares, what installing, upgrading and removing it does to a system, how a version of it is cut, and the apt repository it is published to.

## Borrowed terms

| term | meaning |
| --- | --- |
| `pi` image | The disk image for the Raspberry Pi 5 that `linux-images` publishes, as [PMED](provisioning/medium.md#borrowed-terms) has it. |
| BES Tools | The apt repository `third-party-builds` publishes at `https://tools.ops.tamanu.io/apt`, which holds BES's own packages and those it builds from others' sources. |
| [conffile](https://www.debian.org/doc/debian-policy/ch-files.html#configuration-files) | A file a Debian package declares as configuration, which an upgrade keeps where it was edited locally. |
| [purge](https://www.debian.org/doc/debian-policy/ch-maintainerscripts.html) | Removing a Debian package together with its configuration and state, where a plain removal leaves them. |

## The package

The package MUST be named `bliti`, for the architecture `arm64` alone.

The package MUST install and run on the operating system of the `pi` image.

The daemon the package carries MUST be built with every board ID source of [BID](board-id.md), the TPM's included.

> [!NOTE]
> Which sources a build can see decides which one wins the precedence, so a build without the TPM derives a different secret on a board that has one.

The daemon the package carries MUST report its version with no build tag.

The package's version MUST be the daemon's, with the `-` that opens a pre-release written as `~`, so that apt sorts a pre-release before the release it precedes, as `0.2.0~rc.1` before `0.2.0`.

## What it installs

The package MUST install:

| file | at |
| --- | --- |
| bliti's daemon and command | `/usr/bin/bliti` |
| bliti's service, `bliti.service` | `/usr/lib/systemd/system/bliti.service` |
| the hotspot's unit, `bliti-hostapd@.service` | `/usr/lib/systemd/system/bliti-hostapd@.service` |
| bluetoothd's configuration, making it peripheral-only as [CHN](channel.md#the-device-is-a-peripheral-only) requires | `/usr/share/bliti/bluetoothd.conf` |
| the drop-in pointing `bluetooth.service` at that configuration | `/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf` |
| the drop-in keeping iwd off the hotspot's interface | `/usr/lib/systemd/system/iwd.service.d/10-bliti.conf` |
| the drop-in making journald write the journal to disk often enough to keep a device's last minutes before a power cut, as [DEV](device.md#reporting) reports them | `/usr/lib/systemd/journald.conf.d/10-bliti.conf` |

The package MUST NOT declare any conffile.

The package MUST NOT install `/etc/bliti/daemon.env`, or anything else under `/etc`.

The package MUST NOT install bliti's provisioning mode unit, `bliti-provision.service`.

> [!NOTE]
> Every file the package installs sits where the system's own configuration under `/etc` overrides it, so a deployment changes what it needs without editing a file the package owns, and an upgrade never stops to ask about one.

`bliti.service` MUST run the daemon with the options in `/etc/bliti/daemon.env` where that file exists, and with none where it does not.

## What it depends on

The package MUST depend on:

| package | at least | for |
| --- | --- | --- |
| `bluez` | | bluetoothd, which the channel runs on |
| `iwd` | | the wireless client of [NET](network/overview.md) |
| `hostapd` | | the hotspot |
| `wireless-regdb` | | the regulatory domain setting |
| `systemd` | | systemd-networkd |
| `systemd-resolved` | 258 | per-link resolvers and DNS delegates |

The package MUST depend on the shared libraries the daemon links, at least at the versions it was built against.

The package MUST recommend `tailscale` and `bestool`, and MUST NOT depend on either.

> [!NOTE]
> `tailscale` comes from Tailscale's own repository, which a system may not have configured, and a device without either still runs: it reports no [Tailscale](device-info.md#tailscale), and [Tamanu](device-info.md#tamanu) as broken.

## Installing, upgrading and removing

Installing the package MUST NOT enable or start `bliti.service`.

Installing, upgrading or removing the package MUST NOT enable, disable, mask or unmask any service.

An upgrade MUST restart `bliti.service` where it is running.

Where an install, upgrade or removal adds, changes or removes a file the package installs for bluetoothd, iwd or journald, it MUST restart that service where it is running.

Removing the package MUST stop `bliti.service` and every instance of `bliti-hostapd@.service` that is running.

Removing the package MUST leave `/var/lib/bliti` as it is.

Purging the package MUST delete `/var/lib/bliti`.

Where the system the package is installed into is not running, as in building an image, installing, upgrading or removing it MUST NOT start, stop or restart any service.

## What an installer provides

A system runs bliti as a Tamanu Iti, and upgrades it, only once whoever installs the package has also:

- added BES Tools as a source of packages, at `https://tools.ops.tamanu.io/apt` in the suite `stable` and the component `main`, trusted by the key BES Tools publishes at `https://tools.ops.tamanu.io/apt/bes-tools.gpg.key`, checked against the fingerprint BES Tools publishes for it;
- installed the fleet's options at `/etc/bliti/daemon.env`;
- put each service of [The network's services](provisioning/disk.md#the-networks-services) in its state;
- enabled `bliti.service`.

## Cutting a version

release-plz MUST keep a pull request open on `beyondessential/bliti` that bumps the daemon to the next version, and merging it MUST create the tag `v<version>` on the merged commit, which publishes that version.

The release pull request MUST run the checks any other pull request runs.

A version MUST be published only from a tag `v<version>` on `beyondessential/bliti`, where `<version>` is the version the daemon reports at the tagged commit.

A tag whose version is not the daemon's MUST publish nothing, saying so.

A tag naming a commit that is not on the default branch MUST publish nothing, saying so.

Only release-plz and the repository's administrators MUST be able to create, move or delete a tag whose name starts with `v`.

A version MUST be handed to BES Tools only from the GitHub environment `release` of `beyondessential/bliti`, which MUST allow deployments from tags whose names start with `v`, and from nothing else.

BES Tools' upload role MUST trust `beyondessential/bliti` only as the subject `repo:beyondessential@37430618/bliti@1373408996:environment:release`, the release environment's subject in GitHub's immutable format, which names the organisation and repository by their IDs as well as their names.

> [!NOTE]
> A tag is only a name, and the workflow a tag runs is the tagged commit's own, so a check inside it holds back only a tag pushed at the wrong commit by mistake. Who may create a tag, and the role trusting only what such a tag runs, are what keep a tag off a branch of someone's own from handing a root-installed package to every Iti. A tag that could be moved after its version is published would stop naming the commit its attestation describes.

A version once handed to BES Tools MUST NOT be replaced: handing over a version already handed over MUST fail, and leave the package already there as it was.

The package of each version MUST have an attestation of the build that made it, published beside the build.

## The repository

The package MUST be published to BES Tools, in the suite `stable` and the component `main`, signed with BES Tools' key.

A version MUST be handed to BES Tools by uploading its package as `s3://bes-ops-tools/bliti/<version>/bliti-aarch64-<version>.deb`, `<version>` being the package's own version, from where BES Tools takes it into the repository.

Every version published MUST stay in the repository.
