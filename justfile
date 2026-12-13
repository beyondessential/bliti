# Recipes for working on bliti. `just setup` installs what the browser client's build needs; the
# rest are what CI runs, so the artefact a laptop produces is the artefact CI uploads.

web-app := justfile_directory() / "crates/bliti-web/app"

# The wasm-bindgen CLI and the wasm-bindgen crate are one pair: the bindings the CLI writes call
# into the runtime compiled into the module, so a mismatched pair fails when the module loads. Read
# it from the lockfile rather than stating the version anywhere it could drift from.
wasm_bindgen_version := `grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | grep '^version' | cut -d'"' -f2`

[private]
default:
	@just --list

# Install the toolchain and dependencies the browser client's build needs.
setup:
	rustup target add wasm32-unknown-unknown
	cargo install wasm-bindgen-cli --version {{wasm_bindgen_version}} --locked
	cd {{web-app}} && npm ci

# The wasm-bindgen CLI version this tree builds against, for a CI step that installs a prebuilt one.
wasm-bindgen-version:
	@echo {{wasm_bindgen_version}}

# Build the wasm module and its bindings into the application's source tree.
build-wasm:
	#!/usr/bin/env bash
	set -euo pipefail
	# Vite picks the output up and bundles it like any other module. Everything protocol-shaped is
	# in there; the application around it only drives Web Bluetooth, the camera, and the interface.
	# Without these, rustc bakes the building account's home directory into the panic locations it
	# records, and the module carries them to every browser that loads it. Remapping also makes the
	# artefact the same on any machine. `trim-paths` would do this in the profile, but it is not
	# stabilised.
	remap="--remap-path-prefix=$(rustc --print sysroot)=/rust"
	remap="$remap --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
	remap="$remap --remap-path-prefix=$PWD=/bliti"
	RUSTFLAGS="$remap" cargo build -p bliti-web --target wasm32-unknown-unknown --profile wasm
	wasm-bindgen --target web --no-typescript --out-dir {{web-app}}/src/wasm \
		target/wasm32-unknown-unknown/wasm/bliti_web.wasm

# Build the static bundle an origin serves.
build: build-wasm
	cd {{web-app}} && npm run build
	# Only the bundle an origin serves is precompressed. The harness builds its own, in test mode
	# and to its own directory, and nothing ever serves that one.
	cd {{web-app}} && node precompress.js

# Credentials are the AWS CLI's, found as it always finds them. The URL names the bucket and the
# prefix to write under, as s3://bes-bliti-web/previews/pr-7/, and --prune deletes what the new
# bundle no longer has; --dry-run lists what would be written and deleted, and writes nothing.
#
# Build the static bundle and upload it to an S3 prefix, the way CI does.
deploy url *flags: build
	cd {{web-app}} && node deploy.js {{url}} {{flags}}

# Run a command in the container the daemon builds in (crates/bliti/Containerfile), with Ubuntu's own
# arm64 builds of the libraries it links, under podman or docker, whichever is present;
# CONTAINER_ENGINE picks one. The checkout is the container's working directory.
[private]
in-device-container +command:
	#!/usr/bin/env bash
	set -euo pipefail
	set -- {{command}}
	engine=${CONTAINER_ENGINE:-$(command -v podman || command -v docker || true)}
	if [[ -z $engine ]]; then
		echo "the device build needs podman or docker" >&2
		exit 1
	fi
	image=bliti-build-device
	"$engine" build -q -t "$image" -f crates/bliti/Containerfile crates/bliti >/dev/null
	# Run as the invoking user, so the build is theirs. Rootless podman maps the container's root to
	# them already, and keep-id keeps that mapping for their own uid.
	case $(basename "$engine") in
		podman) user=(--userns=keep-id) ;;
		*) user=(--user "$(id -u):$(id -g)") ;;
	esac
	# The crate registry lives in a named volume, or in the directory BLITI_DEVICE_CARGO names, which
	# CI caches.
	cargo=${BLITI_DEVICE_CARGO:-bliti-build-device-cargo}
	# A path is a directory of the host's, which is relabelled for the container; a name is a volume,
	# which is not. The option goes after the destination, as `-v` takes source:destination:options.
	registry="$cargo:/cargo"
	if [[ $cargo == /* ]]; then
		mkdir -p "$cargo"
		registry="$registry:z"
	fi
	# Its own target directory: the build scripts it compiles link the container's glibc, not the
	# host's, so they cannot share one with a host build.
	"$engine" run --rm "${user[@]}" \
		-v "$PWD:/bliti:z" -w /bliti \
		-v "$registry" \
		-e BLITI_BUILD -e CARGO_TARGET_DIR=target/device \
		"$image" "$@"

# The binary is target/device/aarch64-unknown-linux-gnu/<profile>/bliti: the release profile for a
# development build, dist for what the package ships.
#
# Build the daemon for a 64-bit Arm device.
build-device profile="release":
	just in-device-container cargo build --profile {{profile}} --locked --target aarch64-unknown-linux-gnu -p bliti

# Writes target/deb/bliti_<version>_arm64.deb, built from the dist profile as a published version is.
#
# Build the bliti Debian package (PKG).
deb: (build-device "dist")
	just in-device-container packaging/deb/build.sh target/device/aarch64-unknown-linux-gnu/dist/bliti target/deb

# Needs an arm64 host, or qemu-user registered with binfmt_misc, to run the arm64 image it installs in.
#
# Install the package in a fresh Ubuntu image, upgrade and remove it, and check what each did.
deb-test: deb
	packaging/deb/test.sh target/deb/bliti_*_arm64.deb

# Installs over whichever binary the device's bliti.service runs: /usr/bin/bliti where the package
# laid it out, or wherever an older hand install put it.
#
# Build the daemon, install it on a device as the one its service runs, and restart it.
install-device host: build-device
	ssh {{host}} 'cat >/tmp/bliti-new' <target/device/aarch64-unknown-linux-gnu/release/bliti
	ssh {{host}} 'set -e; \
		bin=$(systemctl show -P ExecStart bliti.service | sed -n "s/.*path=\([^ ;]*\).*/\1/p"); \
		sudo -n systemctl stop bliti; \
		sudo -n install -m755 /tmp/bliti-new "${bin:-/usr/bin/bliti}"; rm -f /tmp/bliti-new; \
		sudo -n systemctl start bliti'

hat-out := justfile_directory() / "target/hat"

# Compile the HAT's device tree overlay from hat/tamanu-iti-v4.dts. Needs dtc.
hat-overlay:
	mkdir -p {{hat-out}}
	dtc -@ -I dts -O dtb -o {{hat-out}}/tamanu-iti-v4.dtbo hat/tamanu-iti-v4.dts

# Build the revision B EEPROM image from hat/tamanu-iti-v4.0.txt. Needs eepmake, which comes in
# Raspberry Pi's raspi-utils-eeprom package.
hat-eeprom:
	mkdir -p {{hat-out}}
	eepmake hat/tamanu-iti-v4.0.txt {{hat-out}}/tamanu-iti-v4.0.eep

provision-out := justfile_directory() / "target/provision"

# Assembles it from the newest `pi` image, with loop devices, dm-crypt and mounts under sudo; see
# provision/README.md for what the host needs. Writes tamanu-iti-provision.img.zst, its .sha256 and
# its manifest into target/provision/.
#
# Build the provisioning image.
provision-image: hat-overlay hat-eeprom
	#!/usr/bin/env bash
	set -euo pipefail
	# Fetched beside the daemon's build, which needs nothing the fetch brings.
	provision/fetch.sh {{provision-out}} &
	fetch=$!
	trap 'kill "$fetch" 2>/dev/null || true' EXIT
	just build-device
	wait "$fetch"
	sudo env BLITI_COMMIT=$(git rev-parse HEAD) provision/build.sh {{provision-out}}

# Check the provisioning image in target/provision/ against its spec, under sudo.
provision-image-test:
	sudo provision/test.sh {{provision-out}}

# Rasterise the application's icons from the logo set in the design library, and copy the SVGs it serves.
icons:
	#!/usr/bin/env bash
	set -euo pipefail
	# The PNG files are committed, because a build must not need a rasteriser; run this only when
	# the logo set changes. Chromium will not offer to install the application unless the manifest
	# carries a 192px and a 512px icon, so those two are what makes it installable at all rather
	# than merely manifested.
	logo="$PWD/.workhorse/design/logo"
	cd {{web-app}}/public
	cp "$logo/tamanu-iti-icon.svg" icon.svg
	cp "$logo/tamanu-iti-icon-small.svg" icon-small.svg
	cp "$logo/tamanu-iti-logo.svg" ../src/logo.svg
	# The maskable icon is the same artwork drawn small enough to sit inside the circle Android
	# crops a maskable icon to, so it is rendered as it is.
	rsvg-convert -w 192 -h 192 icon.svg -o icon-192.png
	rsvg-convert -w 512 -h 512 icon.svg -o icon-512.png
	rsvg-convert -w 192 -h 192 "$logo/tamanu-iti-icon-maskable.svg" -o icon-maskable-192.png
	rsvg-convert -w 512 -h 512 "$logo/tamanu-iti-icon-maskable.svg" -o icon-maskable-512.png
	# iOS takes the home-screen icon from the markup rather than the manifest, and composites it
	# onto black wherever it is transparent, so this one is flattened.
	rsvg-convert -w 180 -h 180 -b '#326699' icon.svg -o apple-touch-icon.png

# Size of the artefact the browser downloads, raw and as an origin would serve it.
size: build-wasm
	#!/usr/bin/env bash
	set -euo pipefail
	wasm={{web-app}}/src/wasm/bliti_web_bg.wasm
	printf '%-10s %9s\n' raw "$(stat -c%s "$wasm")"
	printf '%-10s %9s\n' gzip "$(gzip -9 -c "$wasm" | wc -c)"
	command -v brotli >/dev/null && printf '%-10s %9s\n' brotli "$(brotli -q 11 -c "$wasm" | wc -c)"

test:
	cargo test

# The application's own tests, which fake at the message layer with no wasm and no Bluetooth.
test-web: build-wasm
	cd {{web-app}} && npx playwright test

clippy:
	cargo clippy --all-targets --all-features

# Prove the ProVerif model of the channel handshake and compare against the recorded results.
formal:
	formal/check.sh

fmt:
	cargo fmt
