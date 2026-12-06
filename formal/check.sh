#!/usr/bin/env bash
# Prove each query in queries/ against the model of the channel handshake, under each configuration,
# and compare the results against those recorded in expected/. Prints a diff for each configuration
# whose results moved, and exits non-zero if one did. Set PROVERIF to the binary where it is not on
# PATH; ProVerif's source release builds without its GUI, and so without lablgtk, by
# `./build -nointeract`.
#
# Every query runs as its own process, as many at once as there are processors. The slowest take
# some minutes; one still running after FORMAL_TIMEOUT seconds (default 1800) is stopped and fails,
# since a query whose saturation does not finish never will.
set -euo pipefail

cd "$(dirname "$0")"
export PROVERIF=${PROVERIF:-proverif}
export FORMAL_TIMEOUT=${FORMAL_TIMEOUT:-1800}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
export out

# name, then the libraries loaded before each query, in order.
configurations=(
	"classical noise prologue channel"
	"quantum noise quantum prologue channel"
	"prologue-without-advertised noise mutants/prologue-without-advertised channel"
)

for configuration in "${configurations[@]}"; do
	for query in queries/*.pv; do
		echo "$configuration|$query"
	done
done | xargs -P "$(nproc)" -I{} bash -c '
	IFS="|" read -r configuration query <<<"{}"
	read -r name libs <<<"$configuration"
	args=()
	for lib in $libs; do
		args+=(-lib "$lib")
	done
	log="$out/$name.$(basename "$query" .pv).log"
	status=0
	timeout "$FORMAL_TIMEOUT" "$PROVERIF" "${args[@]}" "$query" >"$log" 2>&1 || status=$?
	# ProVerif gives the variables of a query numeric suffixes that move whenever the model gains or
	# loses a name, so those are dropped, leaving the verdict and the query as written.
	grep "^RESULT" "$log" |
		sed -E "s|^RESULT|$(basename "$query" .pv):|; s/\b([A-Za-z]+)_[0-9]+\b/\1/g" >"$log.results" || true
	if [ "$status" = 124 ]; then
		echo "$(basename "$query" .pv): timed out after ${FORMAL_TIMEOUT}s" >>"$log.results"
	elif ! [ -s "$log.results" ]; then
		echo "$(basename "$query" .pv): no result" >"$log.results"
		grep -m1 -i error "$log" >>"$log.results" || true
	fi
'

failures=0
for configuration in "${configurations[@]}"; do
	read -r name _ <<<"$configuration"
	cat "$out/$name".*.log.results | LC_ALL=C sort >"$out/$name.txt"
	if diff -u "expected/$name.txt" "$out/$name.txt"; then
		echo "ok    $name"
	else
		echo "FAIL  $name"
		failures=$((failures + 1))
	fi
done

exit $((failures > 0))
