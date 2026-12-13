# The reporting test.sh runs its checks through, sourced on the host and mounted into the container,
# so both halves of one run print their results the same way. Sets `failed`, which the script that
# sources this exits with.
# shellcheck shell=bash
# shellcheck disable=SC2034 # failed is read by whatever sources this

failed=0
pass() { echo "ok      $1"; }
fail() { echo "FAILED  $1"; failed=1; }
check() {
	local what=$1
	shift
	if "$@"; then pass "$what"; else fail "$what"; fi
}
