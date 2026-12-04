---
rfc: "2026-12-04-local-packs-and-trust"
title: "Local packs and pack trust"
status: accepted
implementation: partial
authors:
  - claude
created: 2026-12-04
updated: 2026-12-04
issue: https://github.com/deburr-dev/deburr/issues/10
milestone: "0.4.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Local packs and pack trust

## Summary and motivation

No registry before 1.0 (owner decision D4). Packs are embedded in the binary. A user may supply
extra or overriding pack files locally; they are trusted by a sha256 pinned in `deburr.toml` or by
an explicit interactive approval that records the hash. `check` has no network access.

## Observable behaviour

```toml
# deburr.toml
[[pack]]
file   = "packs/mytool.toml"
sha256 = "9f2c..."
```

Unpinned and unapproved in a non-interactive run: exit 2 "pack not trusted" (never "clean"). A
changed file for a pinned id: refused even if once approved. Interactive: show id, revision, digest;
"yes" records the digest. The footer and JSON name each pack's id, revision, digest and source.

## Proof obligations

Proved in Lean and mirrored in Rust (`admit`, `select`): ADM-1 (nothing admitted unless pinned or
exactly approved), ADM-2 (a pin dominates approvals), ADM-3 (incompatible packs are refused whatever
the trust), ADM-4/5, SEL-1..4 (selection is a maximal member, unique, order independent). Tested only:
reading files, hashing, the approvals file, the interactive dialogue.

## Design and boundaries

Kernel: `admit`, `select`. Engine: `PackSource` and `Approvals` ports. Host: file read, sha256,
approvals file under the XDG state directory. No network port. A future registry is another
`PackSource` producing candidates for the same `admit`.

## Compatibility and reversibility

Adding `[[pack]]` to `deburr.toml` and the approvals file format become contracts at 1.0.

## Alternatives

Signed registry with rollback protection (the seed design): a key, a signing workflow and a cache,
deferred past 1.0. Trust-on-first-use without a pin: rejected, approval is per digest.

## Evidence and rollout

`admit`/`select` done in M0. Wiring, ports, host adapters, e2e trust cases and `--locked`: 0.4.0.

## Unresolved questions

Where the approvals file lives and its exact format (XDG state vs config); whether `--pack FILE`
is allowed in `--locked` runs only with a pin.

## Decision log

- 2026-12-04: drafted from owner decision D4.
- 2026-12-04: **accepted by the owner** (D-0004).
