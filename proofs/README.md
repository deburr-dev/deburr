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

The link to Rust is normally **tested** by conformance vectors. For the extracted functions
listed in `claims.toml` it is also **proved** (see below). Parsers, pack tables, rendering and
the LSP are outside this proof boundary.

## Proofs about the Rust ([#24](https://github.com/deburr-dev/deburr/issues/24), partial)

The extraction project is separate from the plain-Lean project above. It requires Tauten 0.6.0,
Docker and the locally available linux/amd64 image
`ghcr.io/tauten-dev/proofs-toolchain:lean-4.35.0-aeneas-c5eb4a2-charon-8cae8fd`.
It does not pull images, fetch dependencies, use CI volumes, or modify the checkout in the
container. `proofs/run.sh` obtains the standard gate and axiom audit from the installed Tauten
template, checks their identity, and assembles a disposable Lake project with the image's
prebuilt dependencies. The specification files it imports are the originals, mounted read-only.

```sh
sh proofs/refresh.sh                  # regenerate proofs/Extracted/DeburrKernel.lean
cargo tauten proofs --live --no-write # check the working tree; do not issue a record
cargo tauten proofs                   # on a clean commit: qualify and record the claims
cargo tauten proofs extract           # separately probe the WHOLE crate (currently fails)
```

The claims gate compiles the production `deburr-kernel` library with `charon cargo
--preset=aeneas --sysroot default`. Its `--start-from` roots select call graphs, not substitute
implementations; the installed Rust sysroot avoids a network-dependent Miri sysroot rebuild.
Aeneas runs with `-backend lean -impl-namespace -abort-on-error`. Review the generated diff
when changing Rust, including source locations. The gate compares a fresh translation byte for
byte, builds the theorems, checks their transitive axiom dependencies, then re-extracts mutated
Rust and requires the corresponding proofs to fail. It does not give proof credit for vector
replay. Use a full run after changing the extraction toolchain or its scripts.

`Proofs/Span.lean` relates containment, hull and disjointness to `Deburr.Span` for *all* pairs
of u32 endpoints, not just constructed well-formed spans. `Proofs/Verdict.lean` covers the
free-node rule, version-dependent verdict and severity resolution; all three agree with
the corresponding Lean functions for all inputs. `Proofs/Exit.lean` proves that `exit_status`
agrees for every severity slice and threshold, including incomplete runs: the remaining slice
length decreases and an in-bounds increment cannot saturate. Composing the extracted verdict
and exit decisions proves end-to-end L3 for a single table-dependent finding outside the verified
range at the default fail threshold. These proofs trust the pinned translator, its Rust library
models and Lean's kernel, not the behaviour of a compiled binary. Vector replay stays independent.

**Not yet extraction-proved:** POS, VER, SEV-3 (suppression accounting), ORD, ADM, SEL and SUG.
`suggest` retains the winner's index rather than a borrowed name. Whole-crate translation still
fails in Aeneas's borrow interpreter when resolving the previous `&str` for the lexical tie
(`match candidates.get(best)` in `suggest.rs`). The isolated parser translates after keeping
one input slice and matching byte values, but its generated code still references unmodelled
standard-library operations (including `Option::copied` and `Try::branch`); this is **not** a
proof of parsing. No opaque declarations are admitted by the selected claims' axiom audit.
Message and digest ordering remain modelled by naturals in the independent specification.
