#!/bin/bash
# Builds the preview into crates/bw-preview/dist. Needs preview.pack in this folder.
set -e
cd "$(dirname "$0")"
[ -s preview.pack ] || { echo "preview.pack is missing; make it with: bw-tools pack-preview <data-dir> preview.pack" >&2; exit 1; }
# Error messages hold source paths; the published file should not name the home folder.
export RUSTFLAGS="--remap-path-prefix=$HOME=~"
cargo build --profile preview --target wasm32-unknown-unknown
rm -rf dist
cp -r web dist
cp ../../target/wasm32-unknown-unknown/preview/bw_preview.wasm dist/
