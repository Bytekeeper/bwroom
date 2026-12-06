#!/bin/bash
# Plays a replay through openbw and through Rust, and compares every frame.
# usage: check_replay.sh <replay> [out-dir]
bwroom="$(dirname "$(realpath "$0")")/../.."
out="${2:-$(mktemp -d)}"; mkdir -p "$out"
"$bwroom/target/release/bw-tools" replay-info "$1" | head -1 | cut -c1-110
"$bwroom/target/reference/trace" "$HOME/Downloads" "$1" "$out/openbw.trace" 2>"$out/openbw.err" || { echo "openbw failed:"; tail -3 "$out/openbw.err"; }
"$bwroom/target/release/bw-tools" trace "$HOME/Downloads" "$1" "$out/rust.trace" || echo "rust failed"
"$bwroom/target/release/bw-tools" compare "$out/openbw.trace" "$out/rust.trace" | head -3
tail -1 "$out/rust.trace" | cut -d' ' -f1,2 | sed 's/^/rust last frame and random state: /'
