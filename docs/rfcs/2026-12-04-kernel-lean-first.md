---
rfc: "2026-12-04-kernel-lean-first"
title: "Kernel claims, Lean first"
status: accepted
implementation: partial
authors:
  - claude
created: 2026-12-04
updated: 2026-12-04
issue: https://github.com/deburr-dev/deburr/issues/9
milestone: "M0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Kernel claims, Lean first

## Summary and motivation

The decisions a linter must not get wrong (where a byte is, which version is newer, how severe a
finding is for the version in use, what an inline directive does, the exit status, whether a pack is
trusted, which pack wins) are specified and proved in Lean 4 before the Rust kernel is written; the
Rust mirrors the Lean definitions and is tied back by generated vectors, a replay test and
mutation calibration. Owner decision D5.

## Observable behaviour

`scripts/proofs` builds the theorems, audits axioms and refuses stale vectors; `cargo test -p
deburr-kernel` replays the Lean-generated vectors; `python3 scripts/kernel_mutants.py` checks that each intentional change to a Rust decision is detected. A
version outside a pack's verified range never raises a severity and never fails a run by itself
(`VRD-3`, `Exit.outside_range_never_fails`).

## Proof obligations

The claims are in `docs/spec/kernel.md` (POS, SPAN, VER, VRD, SEV, EXIT, ORD, ADM, SEL), each with
its Lean theorem and Rust function. Axioms are limited to `propext`, `Classical.choice`,
`Quot.sound` (`proofs/Audit.lean`). **Not proved:** that the Rust implements the Lean definitions
(tested), byte-level string and digest behaviour (modelled as `Nat` in Lean, covered by vectors),
parsers and rendering.

## Design and boundaries

`deburr-kernel` is `no_std`, dependency-free, kernel tier, in the Aeneas-translatable subset. Lean:
plain core, no Mathlib, toolchain pinned in `proofs/lean-toolchain`. Vectors are text
(`proofs/vectors/kernel.txt`) so the Rust test needs no parser dependency.

## Compatibility and reversibility

Changing a claim means changing the Lean first; the vectors diff shows exactly what moved. Costless
to extend; replacing the vector tie with Aeneas extraction is additive.

## Alternatives

Aeneas extraction from the start (the siblings' tier): stronger, but needs the 20 GB proofs image
and constrains authoring before the specification is stable. Proptest-only (no Lean): no theorems.

## Evidence and rollout

Done in M0. Follow-ups: Aeneas extraction (`needs-proof`), `suggest` module, e2e that the CLI uses
the kernel verdict and exit mapping.

## Unresolved questions

Whether to add `proofs/claims.toml` for `cargo tauten proofs` once extraction exists.

## Decision log

- 2026-12-04: drafted and implemented under owner decision D5.
- 2026-12-04: **accepted by the owner** (D-0004).
