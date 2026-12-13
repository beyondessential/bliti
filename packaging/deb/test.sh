#!/usr/bin/env bash
# Check the package at <deb> against PKG: install it in a fresh image of the `pi` image's Ubuntu, as
# a system being built with no service manager running, then as a running one, upgrade it, remove it
# and purge it, and check what each did. Runs the image for the package's own architecture, under
# podman or docker; CONTAINER_ENGINE picks one.
# spec: PKG
set -euo pipefail

deb=$(realpath "${1:?usage: test.sh <deb>}")
here=$(realpath "$(dirname "$0")")
engine=${CONTAINER_ENGINE:-$(command -v podman || command -v docker || true)}
if [[ -z $engine ]]; then
	echo "test.sh needs podman or docker" >&2
	exit 1
fi
arch=$(dpkg-deb --field "$deb" Architecture)

exec "$engine" run --rm -i --platform "linux/$arch" \
	-v "$deb:/tmp/bliti.deb:ro" -v "$here/version.sh:/tmp/version.sh:ro" \
	docker.io/library/ubuntu:26.04 bash -s <<'TEST'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive

failed=0
pass() { echo "ok      $1"; }
fail() { echo "FAILED  $1"; failed=1; }
check() {
	local what=$1
	shift
	if "$@"; then pass "$what"; else fail "$what"; fi
}

# The files the package installs, each with its mode.
files=(
	"/usr/bin/bliti 755"
	"/usr/lib/systemd/system/bliti.service 644"
	"/usr/lib/systemd/system/bliti-hostapd@.service 644"
	"/usr/share/bliti/bluetoothd.conf 644"
	"/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf 644"
	"/usr/lib/systemd/system/iwd.service.d/10-bliti.conf 644"
	"/usr/lib/systemd/journald.conf.d/10-bliti.conf 644"
)
installed() {
	local entry path mode
	for entry in "${files[@]}"; do
		read -r path mode <<<"$entry"
		[[ -f $path && $(stat -c %a "$path") == "$mode" ]] || return 1
	done
}
none_installed() {
	local entry path
	for entry in "${files[@]}"; do
		read -r path _ <<<"$entry"
		[[ ! -e $path ]] || return 1
	done
}

echo "# versions"
check "a release keeps its version" test "$(VERSION=0.2.0 /tmp/version.sh)" = 0.2.0
check "a pre-release is written with ~" test "$(VERSION=0.2.0-rc.1 /tmp/version.sh)" = 0.2.0~rc.1
check "a pre-release sorts before its release" dpkg --compare-versions 0.2.0~rc.1 lt 0.2.0
check "a version with a build tag is refused" bash -c '! VERSION=0.2.0+abc /tmp/version.sh 2>/dev/null'

echo "# the package"
field() { dpkg-deb --field /tmp/bliti.deb "$1"; }
check "it is named bliti" test "$(field Package)" = bliti
check "it is for arm64 alone" test "$(field Architecture)" = arm64
depends=$(field Depends)
for package in bluez iwd hostapd wireless-regdb systemd 'systemd-resolved (>= 258)' libdbus-1-3; do
	check "it depends on $package" grep -qF -- "$package" <<<"$depends"
done
check "it recommends tailscale and bestool" test "$(field Recommends)" = "tailscale, bestool"
check "it depends on neither tailscale nor bestool" bash -c '! grep -qE "tailscale|bestool" <<<"$1"' _ "$depends"
check "it declares no conffile" bash -c '! dpkg-deb --ctrl-tarfile /tmp/bliti.deb | tar -t | grep -q conffiles'
check "it installs nothing under /etc" bash -c '! dpkg-deb --contents /tmp/bliti.deb | grep -q " \./etc/"'
check "it installs no provisioning mode unit" bash -c '! dpkg-deb --contents /tmp/bliti.deb | grep -q bliti-provision'

echo "# installing into a system being built"
apt-get update -q >/dev/null
apt-get install -y -q --no-install-recommends /tmp/bliti.deb >/tmp/apt.log 2>&1 ||
	{ cat /tmp/apt.log; exit 1; }
check "it installs on the pi image's Ubuntu" test "$(dpkg-query -W -f='${Status}' bliti)" = "install ok installed"
check "it installs each file with its mode" installed
version=$(/usr/bin/bliti --version | awk '{ print $2 }')
check "the daemon reports its version with no build tag" bash -c '[[ $1 != *+* ]]' _ "$version"
check "the package's version is the daemon's" test "$(field Version)" = "$(VERSION=$version /tmp/version.sh)"
check "the daemon is not enabled" test ! -e /etc/systemd/system/multi-user.target.wants/bliti.service

# A service manager that records what it is asked, in place of the one a running system has. Docker's
# Ubuntu forbids starting services in policy-rc.d, which a running system would not.
cat >/usr/local/sbin/systemctl <<'EOF'
#!/bin/sh
echo "$*" >>/tmp/calls
EOF
chmod 755 /usr/local/sbin/systemctl
rm -f /usr/sbin/policy-rc.d
calls() { cat /tmp/calls 2>/dev/null || true; }
asked() { grep -qxF -- "$1" /tmp/calls 2>/dev/null; }
reset() { rm -f /tmp/calls; }

reset
dpkg -i /tmp/bliti.deb >/dev/null
dpkg -r bliti >/dev/null
dpkg -i /tmp/bliti.deb >/dev/null
check "a system being built is asked to start, stop and restart nothing" test -z "$(calls)"

echo "# a running system"
mkdir -p /run/systemd/system

reset
dpkg -i /tmp/bliti.deb >/dev/null
check "an upgrade restarts the daemon where it runs" asked "try-restart bliti.service"
unchanged() { ! grep -qE 'bluetooth|iwd|journald' /tmp/calls; }
check "an upgrade changing no service's file restarts no other service" unchanged
untouched() { ! grep -qE '^(enable|disable|mask|unmask|start|restart|reenable)\b' /tmp/calls; }
check "an upgrade enables, disables, masks and starts nothing" untouched

echo "# old drop-in" >>/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf
reset
dpkg -i /tmp/bliti.deb >/dev/null
check "an upgrade changing bluetoothd's file restarts bluetooth.service" asked "try-restart bluetooth.service"
only_bluetooth() { ! grep -qE 'iwd|journald' /tmp/calls; }
check "and no other service" only_bluetooth

mkdir -p /var/lib/bliti
echo state >/var/lib/bliti/network.json
reset
dpkg -r bliti >/dev/null
check "removing stops the daemon and its hotspot" asked "stop bliti.service bliti-hostapd@*.service"
for unit in bluetooth.service iwd.service systemd-journald.service; do
	check "removing restarts $unit, whose file went" asked "try-restart $unit"
done
check "removing enables, disables, masks and starts nothing" untouched
check "removing takes the package's files" none_installed
check "removing leaves /var/lib/bliti" test -f /var/lib/bliti/network.json

reset
dpkg -P bliti >/dev/null
check "purging deletes /var/lib/bliti" test ! -e /var/lib/bliti

reset
dpkg -i /tmp/bliti.deb >/dev/null
check "a fresh install restarts each service whose file it adds" \
	bash -c 'for u in bluetooth.service iwd.service systemd-journald.service; do grep -qx "try-restart $u" /tmp/calls || exit 1; done'
check "a fresh install enables, disables, masks and starts nothing" untouched
check "a fresh install leaves the daemon disabled" test ! -e /etc/systemd/system/multi-user.target.wants/bliti.service

exit "$failed"
TEST
