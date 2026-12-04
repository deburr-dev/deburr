---
rfc: "2026-12-04-architecture-and-tiers"
title: "Architecture, tiers and layers"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-04
updated: 2026-12-04
issue: https://github.com/deburr-dev/deburr/issues/8
milestone: "M0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Architecture, tiers and layers

## Summary and motivation

One repository, one binary (`deburr`), three surfaces (CLI, LSP, JSON contract), eight crates in
tauten tiers and a declared layer order. The full design is `docs/design/02-architecture.md`
(updated for the owner decisions of 2026-12-04); this RFC records the decision and what is built.

## Observable behaviour

`cargo tauten check` passes with an empty baseline; a crate that depends on a later layer, or the
kernel on anything, fails it. `check` has no network capability: no engine signature can name the
network and the host crate has no network dependency.

## Proof obligations

None of its own. The kernel's obligations are in RFC `2026-12-04-kernel-lean-first`.

## Design and boundaries

Layers `kernel, syntax, model, engine, lsp, cli, host, main` (workspace `Cargo.toml`). Tiers:
`deburr-kernel` kernel; syntax, model, engine, lsp, cli core; host and main edge. Effects arrive as
ports (`FsRead`, `Probe`, `PackSource`, `Approvals`); only `deburr-host` implements them. No `Net`
port, no registry adapter (owner decision D4); a `PackSource` seam keeps a post-1.0 registry
possible.

## Compatibility and reversibility

Crate names and layer order are internal before 1.0. The CLI and JSON contracts get their own RFCs.

## Alternatives

Library linked into gripsack; separate CLI and LSP binaries; fewer crates. Rejected in
`docs/design/02-architecture.md` §1.

## Evidence and rollout

Built in M0: workspace, kernel crate, stubs for the rest, `cargo tauten check` clean. Remaining:
syntax (TOML first), model, engine, cli, host in 0.1.0.

## Unresolved questions

Whether `deburr-lsp` stays one crate or splits protocol from transport (decide at 0.5.0).

## Decision log

- 2026-12-04: drafted from the seed design with the owner decisions applied.
- 2026-12-04: **accepted by the owner** (D-0004).
