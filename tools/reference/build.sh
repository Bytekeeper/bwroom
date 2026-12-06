#!/bin/sh
# Only reads the openbw headers; all output goes to this repo's target/ folder.
set -e
root="$(cd "$(dirname "$0")/../.." && pwd)"
openbw="${OPENBW_DIR:-$HOME/dev/openbw/openbw}"
mkdir -p "$root/target/reference"
for tool in trace mpq_crc; do
	g++ -std=c++14 -O2 -w -I"$openbw" "$root/tools/reference/$tool.cpp" -o "$root/target/reference/$tool" &
done
wait
