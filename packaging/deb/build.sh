#!/usr/bin/env bash
# Build the bliti package (PKG) from the daemon at <binary>, as <out>/bliti_<version>_arm64.deb, and
# print the path it wrote. Runs where the arm64 libraries the daemon links are installed, as the
# container `just build-device` builds in has them, since they say which packages it depends on.
# spec: PKG
set -euo pipefail

usage="usage: build.sh <binary> <out>"
binary=$(realpath "${1:?$usage}")
out=${2:?$usage}
repo=$(realpath "$(dirname "$0")/../..")
here=$repo/packaging/deb

# spec: PKG#the-package
crate=$(cargo pkgid --manifest-path "$repo/Cargo.toml" -p bliti)
crate=${crate##*[#@]}
version=$(VERSION=$crate "$here/version.sh")

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root=$stage/bliti

# spec: PKG#what-it-installs
install -D -m 755 "$binary" "$root/usr/bin/bliti"

# Every field of services/files is checked before it is used: the mode reaches `install -m`, the path
# is pasted under the staging root, and the path and unit are spliced into a single-quoted assignment
# in scripts that run as root at install time. A name starting with a letter or digit is neither `.`
# nor `..`, holds no slash, and holds no quote.
plain='^[A-Za-z0-9][A-Za-z0-9._@+-]*$'
bad() {
	echo "services/files: cannot package the row '$file $path $mode $unit': $1" >&2
	exit 1
}

watched=()
while read -r file path mode unit; do
	[[ $file =~ $plain ]] || bad "'$file' is not a plain file name"
	[[ $mode =~ ^[0-7][0-7][0-7]$ ]] || bad "'$mode' is not three octal digits"
	[[ $unit == - || $unit =~ ^[A-Za-z0-9][A-Za-z0-9._@-]*\.[a-z]+$ ]] ||
		bad "'$unit' is neither '-' nor a unit name"
	IFS=/ read -r -a components <<<"$path"
	for component in "${components[@]}"; do
		[[ $component =~ $plain ]] ||
			bad "'$path' is not a relative path of plain components"
	done
	install -D -m "$mode" "$repo/services/$file" "$root/$path"
	[[ $unit == - ]] || watched+=("/$path $unit")
done < <(grep -v -e '^#' -e '^\s*$' "$repo/services/files")
install -D -m 644 "$repo/COPYING" "$root/usr/share/doc/bliti/copyright"

# spec: PKG#what-it-depends-on
# dpkg-shlibdeps reads the target's library packages through a control file of its own, and the
# binary through an objdump that reads arm64 where the host is not.
mkdir -p "$stage/debian"
printf 'Source: bliti\n\nPackage: bliti\nArchitecture: arm64\n' >"$stage/debian/control"
export DEB_HOST_ARCH=arm64
if [[ $(dpkg --print-architecture) != arm64 ]]; then
	export OBJDUMP=aarch64-linux-gnu-objdump
fi
libraries=$(cd "$stage" && dpkg-shlibdeps -O -ebliti/usr/bin/bliti | sed -n 's/^shlibs:Depends=//p')
if [[ -z $libraries ]]; then
	echo "found no libraries the daemon links" >&2
	exit 1
fi

install -d -m 755 "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<EOF
Package: bliti
Version: $version
Architecture: arm64
Maintainer: BES <support@bes.au>
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $libraries, bluez, iwd, hostapd, wireless-regdb, systemd, systemd-resolved (>= 258)
Recommends: tailscale, bestool
Section: net
Priority: optional
Homepage: https://github.com/beyondessential/bliti
Description: QR-anchored BLE device provisioning for the Tamanu Iti
 The bliti daemon, which a client reaches over Bluetooth by scanning the QR
 code on a Tamanu Iti, with the units and the bluetoothd, iwd and journald
 configuration it runs with.
EOF

# The files that configure another service, each with that service, filled into the scripts that
# carry the sentinel, so that they restart a service when one of its files changes. A script that has
# lost the sentinel would ship with an empty list and restart nothing, so it fails the build instead.
lines=$(printf '%s\n' "${watched[@]}")
for script in preinst postinst postrm; do
	filled=
	while IFS= read -r line; do
		if [[ $line == 'watched= # @WATCHED@' ]]; then
			printf "watched='%s'\n" "$lines"
			filled=yes
		else
			printf '%s\n' "$line"
		fi
	done <"$here/$script" >"$root/DEBIAN/$script"
	if [[ -z $filled ]]; then
		echo "$script has no 'watched= # @WATCHED@' line to fill in" >&2
		exit 1
	fi
	chmod 755 "$root/DEBIAN/$script"
done
install -m 755 "$here/prerm" "$root/DEBIAN/prerm"
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) >"$root/DEBIAN/md5sums"

mkdir -p "$out"
deb=$out/bliti_${version}_arm64.deb
dpkg-deb --root-owner-group --build "$root" "$deb" >/dev/null
echo "$deb"
