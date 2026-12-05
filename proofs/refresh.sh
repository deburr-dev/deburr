#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
fresh=$(mktemp); trap 'rm -f "$fresh"' EXIT
sh proofs/run.sh --extract-tar > "$fresh"
mkdir -p proofs/Extracted
tar -C proofs/Extracted -xf "$fresh"
