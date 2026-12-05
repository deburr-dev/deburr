#!/bin/sh
# Inside a disposable toolchain container. Reuse only its prebuilt dependencies.
set -eu
mkdir -p /tmp/deburr/crates /tmp/deburr/proofs/.lake
cd /tmp/deburr
cp -r /repo/crates/deburr-kernel crates/
cp /repo/Cargo.toml /repo/Cargo.lock .
cd proofs
ln -s /work/proofs/.lake/packages .lake/packages
cp /template/gate.py /template/Audit.lean /template/lakefile.toml /template/lake-manifest.json .
cp /template/extract.sh ./translate.sh
cp /repo/proofs/claims.toml /repo/proofs/lean-toolchain /repo/proofs/extract.sh /repo/proofs/Proofs.lean .
cp -r /repo/proofs/Proofs .
if [ -d /repo/proofs/Extracted ]; then cp -r /repo/proofs/Extracted .; fi
cp /template/Proofs/TautenAssumption.lean /template/Proofs/TautenTotal.lean Proofs/
printf '\n[[lean_lib]]\nname = "Deburr"\nsrcDir = "/repo/proofs"\n' >> lakefile.toml
if [ "${1:-}" = --whole-kernel ]; then
  shift
  export DEBURR_WHOLE_KERNEL=1
  set -- --extract-only "$@"
fi
exec python3 gate.py "$@"
