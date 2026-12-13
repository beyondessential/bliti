#!/usr/bin/env bash
# Check the package at <deb> against PKG: install it in a fresh image of the `pi` image's Ubuntu, as
# a system being built with no service manager running, then as a running one, upgrade it, remove it
# and purge it, and check what each did. Runs the image for the package's own architecture, under
# podman or docker; CONTAINER_ENGINE picks one.
# spec: PKG
set -euo pipefail

deb=$(realpath "${1:?usage: test.sh <deb>}")
here=$(realpath "$(dirname "$0")")
repo=$(realpath "$here/../..")
engine=${CONTAINER_ENGINE:-$(command -v podman || command -v docker || true)}
if [[ -z $engine ]]; then
	echo "test.sh needs podman or docker" >&2
	exit 1
fi
arch=$(dpkg-deb --field "$deb" Architecture)

# shellcheck source=packaging/deb/checks.sh
. "$here/checks.sh"

# version.sh maps the daemon's version to the package's over an environment variable and reads
# nothing the package installs, so these run here, rather than each paying a container start and,
# where the package is for another architecture, qemu with it.
# spec: PKG#the-package
echo "# versions"
check "a release keeps its version" test "$(VERSION=0.2.0 "$here/version.sh")" = 0.2.0
check "a pre-release is written with ~" test "$(VERSION=0.2.0-rc.1 "$here/version.sh")" = 0.2.0~rc.1
check "a pre-release sorts before its release" dpkg --compare-versions 0.2.0~rc.1 lt 0.2.0
check "a version with a build tag is refused" bash -c '! VERSION=0.2.0+abc "$1" 2>/dev/null' _ "$here/version.sh"

"$engine" run --rm -i --platform "linux/$arch" \
	-v "$deb:/tmp/bliti.deb:ro" -v "$here/version.sh:/tmp/version.sh:ro" \
	-v "$here/checks.sh:/tmp/checks.sh:ro" -v "$repo/services:/tmp/services:ro" \
	docker.io/library/ubuntu:26.04 bash -s <<'TEST' || failed=1
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive

. /tmp/checks.sh
quietly() {
	if ! "$@" >/tmp/run.log 2>&1; then
		cat /tmp/run.log
		return 1
	fi
}

# The files the package installs: each path, its mode, the file in services/ it is a copy of, `-`
# for the daemon, which is built rather than copied, and the service a change to it restarts, `-`
# for none. Written out here rather than read from services/files, so a row swapped there fails
# this rather than passing through it.
files=(
	"/usr/bin/bliti 755 - -"
	"/usr/lib/systemd/system/bliti.service 644 bliti.service -"
	"/usr/lib/systemd/system/bliti-hostapd@.service 644 bliti-hostapd@.service -"
	"/usr/share/bliti/bluetoothd.conf 644 bliti-bluetoothd.conf bluetooth.service"
	"/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf 644 bliti-bluetooth-dropin.conf bluetooth.service"
	"/usr/lib/systemd/system/iwd.service.d/10-bliti.conf 644 bliti-iwd-dropin.conf iwd.service"
	"/usr/lib/systemd/journald.conf.d/10-bliti.conf 644 bliti-journald.conf systemd-journald.service"
)
watched=()
units=()
for entry in "${files[@]}"; do
	read -r path _ _ unit <<<"$entry"
	[[ $unit == - ]] && continue
	watched+=("$path $unit")
	[[ " ${units[*]} " == *" $unit "* ]] || units+=("$unit")
done
installed() {
	local entry path mode
	for entry in "${files[@]}"; do
		read -r path mode _ <<<"$entry"
		[[ -f $path && $(stat -c %a "$path") == "$mode" ]] || return 1
	done
}
copied() {
	local entry path source
	for entry in "${files[@]}"; do
		read -r path _ source _ <<<"$entry"
		[[ $source == - ]] || cmp -s "/tmp/services/$source" "$path" || return 1
	done
}
none_installed() {
	local entry path
	for entry in "${files[@]}"; do
		read -r path _ <<<"$entry"
		[[ ! -e $path ]] || return 1
	done
}

echo "# the package"
field() { dpkg-deb --field /tmp/bliti.deb "$1"; }
check "it is named bliti" test "$(field Package)" = bliti
check "it is for arm64 alone" test "$(field Architecture)" = arm64
depends=$(field Depends)
# Depends entry by entry, so `systemd` is the dependency bringing systemd-networkd and not a piece
# of `systemd-resolved (>= 258)`.
IFS=',' read -ra entries <<<"$depends"
entries=("${entries[@]# }")
depended() {
	local entry
	for entry in "${entries[@]}"; do
		[[ $entry == "$1" ]] && return 0
	done
	return 1
}
for package in bluez iwd hostapd wireless-regdb systemd 'systemd-resolved (>= 258)'; do
	check "it depends on $package" depended "$package"
done

# The shared libraries the daemon links, which the package depends on at the versions it was built
# against (PKG). A build that lost the `tpm` feature links no libtss2 and derives a different secret
# on a board with a TPM, which nothing else here would notice.
linked() {
	local entry re="^$1 \(>= [^)]+\)$"
	for entry in "${entries[@]}"; do
		[[ $entry =~ $re ]] && return 0
	done
	return 1
}
check "it depends on libc6, at a version" linked libc6
check "it depends on libdbus-1-3, at a version" linked libdbus-1-3
check "it depends on a TPM library, so the daemon reads the TPM" linked 'libtss2-[a-z0-9.-]+'
every_library_versioned() {
	local entry libraries=0 re='^[a-z0-9.+-]+ \(>= [^)]+\)$'
	for entry in "${entries[@]}"; do
		[[ $entry == lib* ]] || continue
		libraries=$((libraries + 1))
		[[ $entry =~ $re ]] || return 1
	done
	((libraries))
}
check "every library it depends on carries the version it was built against" every_library_versioned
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
check "it installs each file as services/ holds it" copied
# The leading `-`: the package installs nothing under /etc, so every device without the fleet's
# options has no such file and the daemon starts with none (PKG).
check "the daemon's unit runs without /etc/bliti/daemon.env" \
	grep -qxF -- 'EnvironmentFile=-/etc/bliti/daemon.env' /usr/lib/systemd/system/bliti.service
version=$(/usr/bin/bliti --version | awk '{ print $2 }')
check "the daemon reports its version with no build tag" bash -c '[[ $1 != *+* ]]' _ "$version"
check "the package's version is the daemon's" test "$(field Version)" = "$(VERSION=$version /tmp/version.sh)"
check "the daemon is not enabled" test ! -e /etc/systemd/system/multi-user.target.wants/bliti.service

# What the installed units and drop-ins run is there to run, read from the units themselves.
programs=()
for entry in "${files[@]}"; do
	read -r path _ <<<"$entry"
	[[ $path == *.service || $path == *.service.d/* ]] || continue
	while read -r program; do
		[[ " ${programs[*]} " == *" $program "* ]] || programs+=("$program")
	done < <(sed -nE 's/^ExecStart=[-@:+!]*(\/[^ ]+).*/\1/p' "$path")
done
check "the installed units name the programs they run" test "${#programs[@]}" -gt 0
for program in "${programs[@]}"; do
	check "$program, which a unit runs, is installed" test -x "$program"
done
configfile=$(sed -nE 's/^ExecStart=.* --configfile=([^ ]+).*/\1/p' \
	/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf)
check "the configuration bluetoothd is pointed at is installed" test -f "$configfile"
# Unbraced, so systemd splits the options on whitespace, as daemon.env's comment says.
check "the daemon's unit passes it \$BLITI_DAEMON_ARGS" \
	grep -qE '^ExecStart=/usr/bin/bliti daemon .*\$BLITI_DAEMON_ARGS( |$)' /usr/lib/systemd/system/bliti.service
check "services/bliti-daemon.env sets BLITI_DAEMON_ARGS" grep -qE '^BLITI_DAEMON_ARGS=.' /tmp/services/bliti-daemon.env

# A service manager that records what it is asked, in place of the one a running system has. Docker's
# Ubuntu forbids starting services in policy-rc.d, which a running system would not.
cat >/usr/local/sbin/systemctl <<'EOF'
#!/bin/sh
echo "$*" >>/tmp/calls
# A call naming any word listed in /tmp/systemctl-fails fails, as a real one does where the service
# refuses its configuration or the daemon crash-loops.
for word in $(cat /tmp/systemctl-fails 2>/dev/null); do
	case " $* " in
	*" $word "*) exit 1 ;;
	esac
done
exit 0
EOF
chmod 755 /usr/local/sbin/systemctl
rm -f /usr/sbin/policy-rc.d
calls() { cat /tmp/calls 2>/dev/null || true; }
asked() { grep -qxF -- "$1" /tmp/calls 2>/dev/null; }
reset() { rm -f /tmp/calls; }

# Install, remove, install again, then upgrade over a changed file, which on a running system would
# restart its service.
reset
dpkg -i /tmp/bliti.deb >/dev/null
dpkg -r bliti >/dev/null
dpkg -i /tmp/bliti.deb >/dev/null
echo "# old drop-in" >>/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf
dpkg -i /tmp/bliti.deb >/dev/null
check "a system being built is asked to start, stop and restart nothing" test -z "$(calls)"

echo "# a running system"
mkdir -p /run/systemd/system

reset
dpkg -i /tmp/bliti.deb >/dev/null
check "an upgrade restarts the daemon where it runs" asked "try-restart bliti.service"
# No call names any watched service other than those given.
only() {
	local unit
	for unit in "${units[@]}"; do
		[[ " $* " == *" $unit "* ]] && continue
		! grep -qF -- "$unit" /tmp/calls 2>/dev/null || return 1
	done
}
check "an upgrade changing no service's file restarts no other service" only
# Each verb a whole argument wherever it falls, so `--now enable` counts and `try-restart` does not.
untouched() {
	! grep -qE '(^| )(enable|disable|mask|unmask|start|restart|reenable)( |$)' /tmp/calls 2>/dev/null
}
check "an upgrade enables, disables, masks and starts nothing" untouched

for entry in "${watched[@]}"; do
	read -r path unit <<<"$entry"
	echo "# old" >>"$path"
	reset
	dpkg -i /tmp/bliti.deb >/dev/null
	check "an upgrade changing $path restarts $unit" asked "try-restart $unit"
	check "and no other service" only "$unit"
done

mkdir -p /var/lib/bliti
echo state >/var/lib/bliti/network.json
reset
dpkg -r bliti >/dev/null
check "removing stops the daemon and its hotspot" asked "stop bliti.service bliti-hostapd@*.service"
for unit in "${units[@]}"; do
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
every_restarted() {
	local unit
	for unit in "${units[@]}"; do
		asked "try-restart $unit" || return 1
	done
}
check "a fresh install restarts each service whose file it adds" every_restarted
check "a fresh install enables, disables, masks and starts nothing" untouched
check "a fresh install leaves the daemon disabled" test ! -e /etc/systemd/system/multi-user.target.wants/bliti.service

echo "# a restart that fails"
# The daemon crash-looping, so its own restart fails too, is the case PKG calls out.
printf '%s\n' daemon-reload bliti.service bluetooth.service >/tmp/systemctl-fails
echo "# newer drop-in" >>/usr/lib/systemd/system/bluetooth.service.d/10-bliti.conf
reset
check "an upgrade whose restarts fail still installs" quietly dpkg -i /tmp/bliti.deb
check "and it tried bluetoothd's restart, which failed" asked "try-restart bluetooth.service"
check "and it tried the daemon's restart, which failed" asked "try-restart bliti.service"
check "and it leaves the package configured" test "$(dpkg-query -W -f='${Status}' bliti)" = "install ok installed"

printf '%s\n' daemon-reload bliti.service bluetooth.service iwd.service systemd-journald.service \
	>/tmp/systemctl-fails
reset
check "a removal whose stop and restarts fail still removes" quietly dpkg -r bliti
check "and it tried the stop that failed" asked "stop bliti.service bliti-hostapd@*.service"
check "and it takes the package's files" none_installed
check "a purge after that still purges" quietly dpkg -P bliti
rm -f /tmp/systemctl-fails

exit "$failed"
TEST

exit "$failed"
