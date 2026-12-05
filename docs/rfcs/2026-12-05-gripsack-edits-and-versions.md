---
rfc: "2026-12-05-gripsack-edits-and-versions"
title: "Gripsack edit authority and lock-derived versions"
status: draft
implementation: not-started
authors:
  - codex
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/70
milestone: "0.2.0"
supersedes: []
superseded_by: []
blocked_on:
  - "Owner decision on native lock evidence and its provenance; edit authority is separately reviewed before 0.5.0."
---

# RFC: Gripsack edit authority and lock-derived versions

These are follow-on proposals to the [accepted read-only layout](2026-12-05-gripsack-workspaces.md), not part of its acceptance. [#70](https://github.com/deburr-dev/deburr/issues/70) tracks target versions; [#69](https://github.com/deburr-dev/deburr/issues/69) tracks managed-path edit safety. Neither is available in `check`.

## Proof obligations

For #70, specify a pure unique-command/provider choice in Lean first. A returned version requires exactly one eligible active provider of that command with a usable release version. Zero or ambiguous providers, even those with equal versions, give no version. Test permutation invariance and an unversioned colliding provider before implementing the Rust mirror. For #69, host observations are tested, not proved; any new edit-authorization decision likewise requires a Lean-first refusal on unknown evidence.

## What a plan cannot authorize (#69)

A desired link can be an **install** over a currently absent path; a desired copy can be **drift** over a foreign regular file. Conversely a just-removed plan entry need not be absent from the current generation. `action=nothing`, equal bytes and a matching filename are not certificates of present ownership. In [Gripsack's deployment contract][deploy], the owned stable link has a specific target through `current`; an arbitrary link resolving into state is **unsafe to edit**, not proof Gripsack owns it. A copy is a normal inode. Replacing a managed link via rename is as unsafe as opening through it; editing the copy creates drift. A block never grants ownership of the containing file.

- For `fix`, `--fix` or editor edits, in **any** layout, deny both mutation and replacement of managed/suspect destinations, state (`$GRIPSACK_HOME`, default `~/.local/share/gripsack`), generations/current, private areas and store objects, including aliases through a parent symlink or hard link. Do not suggest chmod, unlinking, editing a displaced copy or using `--take-over`. A plan is a deny signal, not a permit list; absence from it is not positive evidence a live path is unmanaged. `grip status PATH` is human text in 1.0; do not scrape it or assume `status --json` exists.
- For a live file, direct the user to the unique workspace source **only** if the source, destination, environment and checked bytes can be bound together. Recheck the source itself; never transplant spans from drifted live bytes. If identity, current ownership (particularly copies), or mapping is unavailable, explain why deburr cannot safely redirect or edit; offer source-layout checking instead. Do not fall back to a live write outside layout mode.
- A later source edit needs a positively identified ordinary workspace source distinct from every protected object/destination, a fresh unambiguous mapping for the intended environment, and an unchanged checked document. Check directory/leaf identities and contents again at the edit boundary, refuse multiply linked sources and paths that can be swapped or escaped; do not claim a check-then-write sequence closes a race. With no guarded operation that meets those conditions, **make no edit**. Read-only checking never waits for edit authority.
- LSP: never emit an edit for the live URI or a store URI, including for a copy. Invalidate mappings/actions when the plan, root, environment, manifest/lock, source identity or open document version changes. A saved plan alone cannot detect an intervening `apply`. Only offer a versioned workspace-source edit for the exact checked buffer with independently fresh mapping and guarded identity; if freshness or client-side application safety cannot be established, publish diagnostics on the checked source and **no code action**. Do not open or modify another buffer on the user's behalf. This draft does not promise automatic safe edits from Gripsack 1.0 state.

## Version evidence, not installation detection (#70)

The layout never probes this machine. A caller can already assert versions; otherwise early read-only checking needs no lock reader. For optional lock resolution, the producer supplies a **paired snapshot**: successful `lock --check` and `plan ENV --json` for the same immutable checkout, selected environment and unchanged lock bytes. Deburr must not discover a neighboring lock and assume it belongs to an old plan. For automation the caller can bind the bytes by digest at capture and pass `--gripsack-lock SHA256` with the plan: read only `gripsack.lock` under the specified root and compare that digest. The flag asserts common origin; a digest alone does not attest that two files were produced together. Without the pairing, do not use lock evidence. Interactive consumers must invalidate the pair on change. No update, solve, download or local `--version` fallback.

1. Read TOML `version = 1`, `[[tool]]`, unique workspace `name`, `source`, resolved `version` where present and `[tool.linux-x86_64].bin` (**command → program path**). Respect [v1 reader validity and additive fields][lock]. A lock is for *all* environments and does not record membership. Never choose its first matching tool, use a pack id as a lock key, or infer a command from `bin`'s value.
2. Obtain the pack's command from admitted, reviewed data (`tool.probe.bin` is a spelling in pack format 1, not permission to invoke it); absent a known command, return unknown. Join **this plan's** desired tool row for `~/.local/bin/COMMAND` (`kind=tool`, `mode=link`, named `tool`, concrete `source`) with the uniquely named lock block, requiring `bin[COMMAND]` to equal that tool-relative source. These are [the target environment's published commands][env], including inherited tools, not all `kind=tool` rows: a whole tree, data file, arbitrary `[files]` alias, current-only row or same basename elsewhere cannot establish an exposed command. No evidence from another environment or the host PATH.
3. Confirm the locked release actually versions the program in question: for `github:` the known upstream product and its exact release tag; for `conda:` the known **primary package** and its resolved package version. Use reviewed upstream/package-to-command identity, not the user-chosen tool name. An arbitrary renamed executable or a command bundled from a different package is not such evidence. The public [dotfiles manifest][dots] exposes `ruff` from a Python environment; Python's version is **not** Ruff's version. Do not try to deduce per-file package ownership from Conda's dependency list. Without a confirmed product/command association return unknown.
4. Pass only the complete resolved version string to the existing numeric-dotted parser (including accepted leading `v`); no slicing suffixes from tags, clipping prereleases or using the requirement after `@`. In the upstream [example lock][lock-example], `rg` joins to tool `ripgrep`, not an entry named `rg`; its release is `14.1.1`. `python` has `source="conda:python@3.13"` but resolved `version="3.13.1"`. In [every-source.lock][lock-sources] `jq` is a `url:` download: `1.7.1` in a URL is not a version fact. `git:` revs (even a tag in the declaration), `url:`, `path:`, absent/OS commands, empty `bin`, unsupported source, unparseable version, wrong environment, ambiguous matches **even at the same version**, and missing/stale/unusable lock evidence all produce **unknown** from this resolver. A syntactically invalid or unsupported lock yields no partial confirmations. Explain discarded optional evidence without treating it as a config finding. An invalid *plan* is different: there is then no layout to check.

Caller-supplied versions still outrank project evidence; an explicit deburr project version takes precedence over this inferred project input. No host probe fills an unknown in this mode. If no other input resolves it, report `tool_version:null`, `version_source:"unknown"`, `standing:"assumed-version"`. Standing by itself never fails the run (L3); actual syntax or pack findings can. A known locked version is a target version, not proof of what the user's shell actually runs.

**Wire choice before first release.** The [wire RFC](2026-12-05-diagnostics-and-wire.md#compatibility-and-reversibility) currently defines a closed `version_source` enum. Recommend that the owner amend the **unreleased** v1 schema to include `gripsack-lock` before it ships: the consumer can distinguish native lock evidence without selecting another protocol. No frame should claim that source until #70 implements the join. Until agreed, the accepted v1 contract stands. A host that independently resolves and explicitly passes a version is genuinely `caller`; a native lock read is not. If v1 has already shipped without this variant, do not silently add it, relabel it as `probe`, or pretend it came from `deburr.toml`: version the breaking change explicitly. The read-only layout needs no wire change.

## Proposed delivery checks

| Gate | Consumer-visible result |
|---|---|
| #69, before any write surface: fixture with a live `current` link, a regular copy and a foreign regular file with identical bytes, block with user lines, nested symlink/hard-link aliases and a destination no longer desired. Change the generation, source, or document version between diagnosis and action. | Neither live bytes nor link targets, store, generations or foreign files change. Uncertain identity has no edit; no stale LSP `WorkspaceEdit`. A permitted future source edit changes only the checked workspace source and exact range. |
| #70, after proof/adapter work: use both linked public lock fixtures with plan rows for two environments, renamed providers, inherited command, mismatched program path, unversioned competitor, other Conda package's command, unsupported/malformed lock, mismatched digest, suffix tag and absent OS tool. | Only the active unique confirmed GitHub/Conda version reaches standing. The others remain unknown; no probes or version-only status 1. Schema fixtures must distinguish an actual caller assertion from a native lock lookup and preserve every already-shipped reader. |

## Decision log

- 2026-12-05: carried forward from the [joint grooming review](2026-12-05-gripsack-workspaces-grooming.md). The owner accepted only the read-only #68 slice. Both follow-ons remain drafts.

[deploy]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/docs/spec/deploy.md
[lock]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/docs/spec/lock.md
[env]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/docs/spec/env.md
[dots]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/crates/gripsack-manifest/tests/fixtures/ok/rfc-dotfiles.toml
[lock-example]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/crates/gripsack-manifest/tests/fixtures/lock/ok/rfc-example.lock
[lock-sources]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/crates/gripsack-manifest/tests/fixtures/lock/ok/every-source.lock
