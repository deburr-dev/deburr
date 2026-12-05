# proofs/

Lean 4 specification and proofs of the `deburr-kernel` decisions. Lean first: the definitions in
`Deburr/*.lean` are the specification and the theorems are proved here **before** the Rust kernel
mirrors them (owner decision, 2026-12-04; RFC `2026-12-04-kernel-claims-lean-first`).

| | |
|---|---|
| Toolchain | `lean-toolchain`: `leanprover/lean4:v4.35.0` (the version the sibling projects pin). Plain Lean core, no Mathlib, no Aeneas, so `lake build` takes seconds and needs no container |
| Modules | `Position`, `Span`, `Version`, `Verdict` (verdict, severity layers, suppression), `Exit`, `Order`, `Admit` (pack admission and selection), `Suggest` (bounded distance and nearest key) |
| Audit | `Audit.lean` fails the build if any theorem in namespace `Deburr` depends on anything beyond `propext`, `Classical.choice`, `Quot.sound` (so no `sorry`, no `native_decide`, no user axiom). `scripts/proofs` also greps for them |
| Tie to Rust | `Vectors.lean` evaluates the Lean definitions on a fixed, mostly exhaustive input set and prints `vectors/kernel.txt`. The gate regenerates it and refuses drift; `crates/deburr-kernel/tests/lean_vectors.rs` replays every line against the Rust kernel; `scripts/kernel_mutants.py` checks that mutants of the Rust code are caught |

```sh
scripts/proofs            # build theorems, audit axioms, check vectors are current
scripts/proofs --write    # after editing Lean: regenerate proofs/vectors/kernel.txt
cargo test -p deburr-kernel --test lean_vectors
python3 scripts/kernel_mutants.py
```

## What is and is not proved

Proved (Lean, over the definitions in `Deburr/`): the claims in [docs/spec/kernel.md](../docs/spec/kernel.md).

Not proved: that the Rust code implements those definitions. That link is **tested**: exhaustive or
fixed vector sets, replayed and mutation-calibrated, not a proof. Finding messages are modelled by ranks and
digests by naturals in Lean; byte-level behaviour (UTF-8 columns, message order, big-endian digests)
is covered by the vectors, not by theorems. Closing the gap with Charon/Aeneas extraction of
`deburr-kernel` (the siblings' proof tier, `cargo tauten proofs`) is tracked as a later milestone
item; the vectors then become a cross-check instead of the only link.
Parsers, pack tables, rendering and the LSP are not in the kernel and are tested only.
