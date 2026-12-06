#!/bin/bash
# Measures which game logic the given replay folders reach. Output goes to target/cov.
# usage: tools/coverage.sh <data-dir> <replay-dir>...
set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
cov="$root/target/cov"
data="$1"; shift
RUSTFLAGS="-C instrument-coverage" cargo build --release -p bw-tools --target-dir "$cov/build" --manifest-path "$root/Cargo.toml" 2>&1 | tail -1
rm -f "$cov"/prof/*.profraw
mkdir -p "$cov/prof" "$cov/traces"
one() {
	LLVM_PROFILE_FILE="$cov/prof/%p.profraw" timeout 1200 "$cov/build/release/bw-tools" trace "$data" "$1" "$cov/traces/$(basename "$1")" >/dev/null 2>&1 || true
}
export -f one
export cov data
for dir in "$@"; do
	find "$dir" -maxdepth 1 -iname '*.rep' ! -name 'Big_Game*' -print0
done | xargs -0 -P "$(nproc)" -I{} bash -c 'one "$1"' _ {}
bin="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin"
"$bin/llvm-profdata" merge -sparse "$cov"/prof/*.profraw -o "$cov/all.profdata"
"$bin/llvm-cov" report "$cov/build/release/bw-tools" -instr-profile="$cov/all.profdata" --ignore-filename-regex='(/rustc/|\.cargo/|bw-tools/|bw-formats/|bw-types/)' > "$cov/report.txt"
"$bin/llvm-cov" show "$cov/build/release/bw-tools" -instr-profile="$cov/all.profdata" --ignore-filename-regex='(/rustc/|\.cargo/|bw-tools/|bw-formats/|bw-types/)' --show-line-counts --show-instantiations=false > "$cov/show.txt"
