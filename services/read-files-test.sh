#!/usr/bin/env bash
# Check services/read-files: that the layout beside it passes, and that a row carrying a field the
# builders must not act on is refused rather than reaching `install -m`, the root a path is pasted
# under, or the maintainer scripts a unit is spliced into. Needs nothing but bash, and runs on any
# host.
# spec: PKG#what-it-installs
# shellcheck disable=SC2329 # every check below is run by name, through `check`
set -euo pipefail

here=$(realpath "$(dirname "$0")")
reader=$here/read-files

failed=0
pass() { echo "ok      $1"; }
fail() {
	echo "FAILED  $1"
	failed=1
}
check() {
	local what=$1
	shift
	if "$@"; then pass "$what"; else fail "$what"; fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The rows given are read as a layout of their own, so one bad row is all the reader sees, with what
# it printed and what it complained of kept for the checks that read them.
reads() {
	printf '%s\n' "$@" >"$work/files"
	"$reader" "$work/files" >"$work/out" 2>"$work/err"
}
refuses() { ! reads "$@"; }
said() { grep -qF -- "$1" "$work/err"; }
printed() { test "$(wc -l <"$work/out")" = "$1"; }

good='bliti.service usr/lib/systemd/system/bliti.service 644 bluetooth.service'

echo "# the layout the builders read"
layout_passes() { "$reader" >/dev/null; }
every_row() { test "$("$reader" | wc -l)" = "$(grep -cv -e '^#' -e '^\s*$' "$here/files")"; }
four_fields() { ! grep -qvE '^[^ ]+ [^ ]+ [0-7]{3} [^ ]+$' <<<"$("$reader")"; }
skips_comments() { reads '# a comment' '' '	 ' "$good" && printed 1; }
check "services/files passes" layout_passes
check "it prints a row for every file services/files lists" every_row
check "every row it prints is the four fields" four_fields
check "comments and blank lines are skipped" skips_comments

echo "# rows it takes"
check "a plain row" reads "$good"
check "a row that restarts nothing" reads 'bliti.service usr/lib/systemd/system/bliti.service 644 -'
check "a templated unit" reads 'bliti-hostapd@.service usr/lib/systemd/system/bliti-hostapd@.service 644 -'
check "a mode only its owner reads" reads 'bliti.service usr/lib/systemd/system/bliti.service 600 -'
check "a mode its group reads and runs" reads 'bliti.service usr/lib/systemd/system/bliti.service 750 -'

echo "# modes it refuses"
check "a setuid mode" refuses 'bliti.service usr/lib/systemd/system/bliti.service 4755 -'
check "a mode that is not octal" refuses 'bliti.service usr/lib/systemd/system/bliti.service 8ad -'
check "a mode of two digits" refuses 'bliti.service usr/lib/systemd/system/bliti.service 44 -'
check "a mode anyone writes" refuses 'bliti.service usr/lib/systemd/system/bliti.service 666 -'
check "a mode anyone writes and runs" refuses 'bliti.service usr/lib/systemd/system/bliti.service 777 -'
check "a mode its group writes" refuses 'bliti.service usr/lib/systemd/system/bliti.service 664 -'

echo "# paths it refuses"
check "a path climbing out of the root" refuses 'bliti.service ../../../etc/cron.d/x 644 -'
check "a path with a .. component" refuses 'bliti.service usr/../../etc/cron.d/x 644 -'
check "an absolute path" refuses 'bliti.service /etc/cron.d/x 644 -'
check "a path with a quote in it" refuses "bliti.service usr/lib/x';reboot;' 644 -"
check "a path ending in a slash" refuses 'bliti.service usr/lib/x/ 644 -'
check "a path two rows name" refuses "$good" 'bliti-iwd-dropin.conf usr/lib/systemd/system/bliti.service 644 -'

echo "# sources it refuses"
check "a source outside services/" refuses '../../COPYING usr/lib/systemd/system/x.service 644 -'
check "a source that is the parent" refuses '.. usr/lib/systemd/system/x.service 644 -'
check "a quoted source" refuses "bliti.service' usr/lib/systemd/system/x.service 644 -"

echo "# units it refuses"
check "a quoted unit" refuses "bliti.service usr/lib/x 644 bluetooth.service'"
check "two units in the column" refuses 'bliti.service usr/lib/x 644 bluetooth.service iwd.service'
check "a unit with no type" refuses 'bliti.service usr/lib/x 644 bluetooth'
check "a row with the unit left off" refuses 'bliti.service usr/lib/x 644'

echo "# what it refuses with"
reads 'bliti.service usr/lib/x 4755 -' || true
check "it names the row it refused" said "bliti.service usr/lib/x 4755 -"
check "it says what was wrong with it" said "is not three octal digits"
check "it installs none of a layout it refused" printed 0
reads "$good" 'bliti.service usr/lib/x 644 bluetooth' || true
check "it prints none of the rows before the one it refused" printed 0

echo "# layouts it refuses"
no_file() { ! "$reader" "$work/no-such-file" 2>/dev/null; }
check "one that lists no file" refuses '# nothing here'
check "one that is not there" no_file

exit "$failed"
