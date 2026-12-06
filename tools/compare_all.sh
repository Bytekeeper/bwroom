#!/bin/bash
# Plays every replay through openbw and through Rust, and reports the first frame that differs.
# usage: tools/compare_all.sh <data-dir> <replay-dir> [seconds-per-replay]
root="$(cd "$(dirname "$0")/.." && pwd)"
export data="$1" limit="${3:-280}" out="$root/target/traces" root
mkdir -p "$out/openbw" "$out/rust"
one() {
	f="$1"; n="$(basename "$f")"
	# With REUSE_OPENBW set, only Rust runs: much faster when openbw and the replays have not changed.
	if [ -n "$REUSE_OPENBW" ] && [ -e "$out/openbw/$n" ]; then
		a=reused
	else
		timeout "$limit" "$root/target/reference/trace" "$data" "$f" "$out/openbw/$n" 2>"$out/openbw/$n.err"; a=$?
	fi
	timeout "$limit" "$root/target/release/bw-tools" trace "$data" "$f" "$out/rust/$n" 2>"$out/rust/$n.err"; b=$?
	echo "openbw=$a rust=$b $("$root/target/release/bw-tools" compare "$out/openbw/$n" "$out/rust/$n" 2>&1 | head -1) :: $n"
}
export -f one
find "$2" -maxdepth 1 -iname '*.rep' -print0 | xargs -0 -P "$(nproc)" -I{} bash -c 'one "$1"' _ {}
