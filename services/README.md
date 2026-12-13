# Device-side requirements

What a bliti device needs beyond the `bliti` binary: the systemd unit; the
bluetoothd configuration BLI-CHN's peripheral-only requirement calls for; for
the network configuration module, the hostapd unit bliti drives and the iwd
drop-in keeping iwd off the hotspot's interface; and on a device with a backup
supply, the journald drop-in that keeps the log's last minutes before a power
cut. Each file in this directory says why it exists.

The bliti Debian package (PKG, `packaging/deb/`) installs them, at the paths
`files` beside this one lists, and declares the packages below as its
dependencies. `files` is the one statement of that layout: both the package's
build and the provisioning image read it through `read-files`, which checks
every field of every row before a builder acts on it, and which
`read-files-test.sh` checks. `just deb` builds the package, `just deb-test`
checks it, and a `v*` tag publishes it to BES Tools, BES's apt repository at
`https://tools.ops.tamanu.io/apt` (`.github/workflows/release.yml`).

Two files are not the package's:

- **`bliti-daemon.env`** is the fleet's options, which whoever installs the
  package installs at `/etc/bliti/daemon.env`: the `--tailnet` a device
  accepts, and the `stack` backend for the network configuration. Without it a
  device accepts any tailnet and configures no network. A ping with no machine
  named tests `canopy`, unless `--ping-default` names another.
- **`bliti-provision.service`** runs bliti in provisioning mode, and only the
  provisioning image installs it, in place of `bliti.service`, never beside
  it. `provision/` builds that image, and holds the rest of what it installs.

## Installing the package

The package installs bliti and enables nothing. A system runs it as a Tamanu
Iti once whoever installs the package has also done what PKG's "What an
installer provides" lists:

- added BES Tools as an apt source, so the system can upgrade bliti from it:

  ```sh
  curl -fsSL https://tools.ops.tamanu.io/apt/bes-tools.gpg.key -o bes-tools.key
  gpg --show-keys bes-tools.key
  ```

  The key comes down the same connection to the same host the source then
  trusts, so fetching it vouches for nothing: check the fingerprint `gpg`
  prints against the one BES Tools publishes, and only then trust it:

  ```sh
  gpg --dearmor -o bes-tools.gpg bes-tools.key
  sudo install -m 0755 -d /etc/apt/keyrings
  sudo install -m 0644 bes-tools.gpg /etc/apt/keyrings/bes-tools.gpg
  echo "deb [signed-by=/etc/apt/keyrings/bes-tools.gpg] https://tools.ops.tamanu.io/apt stable main" \
    | sudo tee /etc/apt/sources.list.d/bes-tools.list
  ```

- installed `bliti-daemon.env` at `/etc/bliti/daemon.env`;
- left `iwd.service` disabled and not masked, masked `hostapd.service`, and
  disabled or masked `wpa_supplicant.service` (PDSK, "The network's services");
- enabled `bliti.service`.

An upgrade restarts the daemon where it is running, and restarts bluetoothd,
iwd or journald only where it changes the file that configures it. Removing the
package leaves `/var/lib/bliti`, where the daemon keeps its sticker secret, the
case history and the network configuration it holds; purging it deletes them.

## Packages bliti needs

### Depended on

- **`bluez`** for bluetoothd, which the GATT server runs on. It has to be
  peripheral-only, which is what `bliti-bluetoothd.conf` and
  `bliti-bluetooth-dropin.conf` are for.
- **`hostapd`** for the hotspot. Nothing else here puts a radio into AP mode.
- **`wireless-regdb`** for the kernel's regulatory database, which is what makes
  the regulatory domain setting mean anything. Without it a device is held to
  the world domain and never gets the local channel set, which is the restricted
  behaviour an unset domain is specified to fall back to rather than something
  to rely on. `crda` is obsolete on any kernel this targets and is not wanted:
  the kernel reads `/lib/firmware/regulatory.db` itself.
- **`iwd`** for the wireless client, with `bliti-iwd-dropin.conf` keeping it
  off the hotspot's interface.
- **`systemd`** for systemd-networkd, which does the addressing. A hotspot needs
  no separate DHCP server, because networkd carries its own (`DHCPServer=`).
- **`systemd-resolved`**, at 258 or later, for per-link resolvers. A
  candidate's own resolvers are written as a DNS delegate
  (`/etc/systemd/dns-delegate.d`), which is what keeps the site's own names
  going to the site's resolvers, and delegates first appear in 258.
- The libraries the daemon links, dbus and tpm2-tss, which the package's build
  works out from the binary.

### Recommended

- **`tailscale`**, from Tailscale's own repository, pinned to the version the
  shapes recorded in `crates/bliti/src/tailscale/fixtures/` came from (see the
  README there). bliti talks to tailscaled's local API over its socket, which
  is not a stability promise by Tailscale, and runs `tailscale netcheck` as a
  command. The daemon runs as root, which is what lets it change Tailscale's
  preferences. A device with no `tailscale` package reports no Tailscale and
  lists no act, since the network check is that package's command.
- **`bestool`**, from BES Tools, run from the path. bliti reads Tamanu's state
  and versions with `bestool tamanu status --json`, finds out whether Tamanu is
  installed with `bestool tamanu find`, and starts or restarts it with
  `bestool tamanu start` and `bestool tamanu restart`. The daemon runs as root,
  which `bestool` needs to read the versions of running containers. A device
  without `bestool` reports Tamanu as `broken`, and one without a Tamanu
  installation reports it as `absent`. `crates/bliti/src/tamanu/fixtures/`
  holds the status shapes the tests read, written from `bestool`'s own structs
  and not captured from a device (see the README there).

An image that bliti's network configuration runs on ships no netplan
configuration and no wpa_supplicant service. netplan renders into
`/run/systemd/network` ahead of bliti's files (`10-netplan-*` sorts before
`50-bliti-*`, and networkd takes the first file that matches), and
wpa_supplicant would contend with iwd for the radio.

## What the image already ships

Observed on the `tamanu-iti-v4-prototype` board in September 2026, a Raspberry
Pi 5 on Ubuntu 26.04 with the Cypress CYW43455 radio. Evidence about one image
at one moment, not a guarantee: the package declares what it needs whether or
not an image is believed to carry it.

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
