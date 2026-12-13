#!/usr/bin/env bash
# Print the package's version for the daemon's version in VERSION: the same, with the `-` that opens
# a pre-release written as `~`, so that apt sorts a pre-release before its release (PKG).
# spec: PKG#the-package
set -euo pipefail

version=${VERSION:?VERSION must name the version the daemon reports}
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
	echo "cannot package version $version: only a pre-release of letters, digits and dots, and no build tag" >&2
	exit 1
fi
echo "${version/-/\~}"
