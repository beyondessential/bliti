# Device-side requirements

What a bliti device needs beyond the `bliti` binary: the systemd unit; the
PAM service, `bliti.pam`, the control password is checked under; the
bluetoothd configuration BLI-CHN's peripheral-only requirement calls for; for
the network configuration module, the hostapd unit bliti drives and the iwd
drop-in keeping iwd off the hotspot's interface; and on a device with a backup
supply, the journald drop-in that keeps the log's last minutes before a power
cut. Each file in this directory says where it installs and why it exists.

`bliti-provision.service` is the odd one out: only the provisioning image installs it, and it runs in
place of `bliti.service`, never beside it. `provision/` builds that image, and holds the rest of what
it installs.

This file records the packages a device needs at runtime. The provisioning
medium carries `iwd` and `hostapd`, with what they depend on that the `pi`
image lacks, and installs them on the disk with the rest of bliti; anything
else is by hand. It is written down so that a Debian package, when there is
one, can declare them as `Depends` instead of rediscovering them one failure at
a time.

## Packages bliti needs

### Today

- **`bluez`** for bluetoothd, which the GATT server runs on. It has to be
  peripheral-only, which is what `bliti-bluetoothd.conf` and
  `bliti-bluetooth-dropin.conf` beside this file are for.
- **`libpam0g`** and **`libpam-modules`** for checking the control password
  through the system's own authentication, under `bliti.pam` beside this file.
  Every Debian and Ubuntu image already carries both.

### For Tailscale

- **`tailscale`**, pinned to the version the shapes recorded in
  `crates/bliti/src/tailscale/fixtures/` came from (see the README there). bliti
  talks to tailscaled's local API over its socket, which is not a stability
  promise by Tailscale, and runs `tailscale netcheck` as a command. The daemon
  runs as root, which is what lets it change Tailscale's preferences. A device
  with no `tailscale` package reports no Tailscale and lists no act, since the
  network check is that package's command.
- **`bliti-daemon.env`**, installed at `/etc/bliti/daemon.env`, carries the
  fleet's `--tailnet`, and runs the network configuration on the `stack`
  backend. Without it a device accepts any tailnet and configures no network. A
  ping with no machine named tests `canopy`, unless `--ping-default` names
  another.

### For Tamanu

- **`bestool`**, which ships in the device's OS image and is run from the path.
  bliti reads Tamanu's state and versions with `bestool tamanu status --json`,
  finds out whether Tamanu is installed with `bestool tamanu find`, and starts
  or restarts it with `bestool tamanu start` and `bestool tamanu restart`. The
  daemon runs as root, which `bestool` needs to read the versions of running
  containers. A device without `bestool` reports Tamanu as `broken`, and one
  without a Tamanu installation reports it as `absent`.
- `crates/bliti/src/tamanu/fixtures/` holds the status shapes the tests read,
  written from `bestool`'s own structs and not captured from a device (see the
  README there).

### For the network configuration module

- **`hostapd`** for the hotspot. Nothing else here puts a radio into AP mode.
- **`wireless-regdb`** for the kernel's regulatory database, which is what makes
  the regulatory domain setting mean anything. Without it a device is held to
  the world domain and never gets the local channel set, which is the restricted
  behaviour an unset domain is specified to fall back to rather than something
  to rely on. `crda` is obsolete on any kernel this targets and is not wanted:
  the kernel reads `/lib/firmware/regulatory.db` itself.
- **`iwd`** for the wireless client, with `bliti-iwd-dropin.conf` beside this
  file keeping it off the hotspot's interface.
- **`systemd-resolved`**, at systemd 258 or later, for per-link resolvers. A
  candidate's own resolvers are written as a DNS delegate
  (`/etc/systemd/dns-delegate.d`), which is what keeps the site's own names
  going to the site's resolvers, and delegates first appear in 258.

An image that bliti's network configuration runs on ships no netplan
configuration and no wpa_supplicant service. netplan renders into
`/run/systemd/network` ahead of bliti's files (`10-netplan-*` sorts before
`50-bliti-*`, and networkd takes the first file that matches), and
wpa_supplicant would contend with iwd for the radio.

The wireless client, wired addressing and the resolvers are all supplied by
whichever backend gets chosen, so their packages are listed under that choice
below rather than here.

A hotspot needs no separate DHCP server on the systemd-networkd route, because
networkd carries its own (`DHCPServer=`). On another backend it may, and
`dnsmasq-base` is the usual answer.

## The backend choice decides the rest

The working doc leaves open what configures the network underneath. The
dependency list forks on that answer, and this is one input to it:

| choice | package | in the prototype image |
| --- | --- | --- |
| systemd-networkd with wpa_supplicant | `wpasupplicant`, plus `systemd` for networkd | already there |
| NetworkManager | `network-manager` | not installed, and never has been |
| iwd with systemd-networkd | `iwd` | not installed, and never has been |

The image already carries everything the first option wants, and neither of the
other two has ever been on this board. That is not on its own a reason to pick
the first, since the backends differ in what they make easy, but it is a real
cost against the other two and it was not obvious before someone looked.

## What the image already ships

Observed on the `tamanu-iti-v4-prototype` board in September 2026, a Raspberry
Pi 5 on Ubuntu 26.04 with the Cypress CYW43455 radio. Evidence about one image
at one moment, not a guarantee: a package a deb needs is declared whether or not
an image is believed to carry it.

| package | version | note |
| --- | --- | --- |
| `bluez` | 5.85 | |
| `wpasupplicant` | 2:2.11 | running, idle |
| `iw` | 6.17 | |
| `wireless-regdb` | 2026.05.30 | domain was `country 00`, the world default |
| `netplan.io` | 1.2 | configures ethernet only |
| `systemd` | 259.5 | networkd and resolved both active |
| `hostapd` | 2:2.11 | installed by hand for the AP mode spike |

`hostapd` was the only one missing. It is installed on that board now, and
masked so it does not start on its own, since the network module is meant to
drive it rather than have it come up from a unit file of its own.
