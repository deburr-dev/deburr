#!/bin/sh
# Use the installed Tauten 0.6 proof driver/audit without replacing the independent
# Deburr specification Lake project. No container shares a cache, network or writable checkout.
set -eu
cd "$(dirname "$0")/.."
image=ghcr.io/tauten-dev/proofs-toolchain:lean-4.35.0-aeneas-c5eb4a2-charon-8cae8fd
missing() { printf 'TAUTEN-PROOFS {"stage":"tools","status":"missing","detail":"%s"}\n' "$1"; exit 3; }
id=$(docker image inspect --format '{{.Id}}' "$image") || missing 'pinned local proofs image unavailable'
[ "$(cargo tauten --version)" = 'cargo-tauten 0.6.0' ] || missing 'cargo-tauten 0.6.0 required'
template=$(mktemp -d); trap 'rm -rf "$template"' EXIT
cp Cargo.toml Cargo.lock "$template"
ln -s "$PWD/crates" "$template/crates"
CARGO_NET_OFFLINE=true cargo tauten init --manifest-path "$template/Cargo.toml" --proofs deburr-kernel --write >/dev/null
# Pin the exact template inputs, not just the CLI's version string.
hash=$(cd "$template/proofs" && sha256sum gate.py Audit.lean Proofs/TautenTotal.lean Proofs/TautenAssumption.lean extract.sh lakefile.toml lake-manifest.json | sha256sum)
[ "${hash%% *}" = 39943082078d91abc01c260bdd0effe0003368c03645615232d44d3d1db5c310 ] || missing 'unexpected Tauten proof template'
docker run --rm --init --pull never --network none --cpus 2 --memory 4g --memory-swap 4g --pids-limit 512 \
  -e TAUTEN_PROOFS_IMAGE_ID="$id" -e CARGO_NET_OFFLINE=true \
  -v "$PWD:/repo:ro" -v "$template/proofs:/template:ro" -w /work "$id" \
  sh /repo/proofs/container.sh "$@"
