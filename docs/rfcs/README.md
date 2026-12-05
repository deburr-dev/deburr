# deburr RFCs

Start with a [GitHub issue](https://github.com/deburr-dev/deburr/issues). Issues track the problem, work and closure;
[milestones](https://github.com/deburr-dev/deburr/milestones) group accepted work by release, or `Later`. An RFC records a design
and why it was chosen. Neither an issue nor an RFC is a release receipt. The process is gripsack's
(owner-only acceptance), with writfold's front-matter checker.

## When to write an RFC

CLI verbs, flags, exit statuses or output shapes; the `diagnostics` and `request` frames; the pack
format and canonical pack bytes; local-pack trust (pins, approvals, probing); new kernel decision
logic; a new format parser and its projection; a new dependency, platform or release policy that is
costly to undo; any exception to `AGENTS.md`. **Not** for bug fixes, pack data or upkeep. See
[Contributing](../../CONTRIBUTING.md) and [Governance](../../GOVERNANCE.md).

## Propose and decide

1. Find or open the issue. The owner triages it; `needs-rfc` means the design must be reviewed
   before implementation.
2. Copy [0000-template.md](0000-template.md) to `YYYY-MM-DD-kebab-title.md`. Use the drafting date,
   not a serial number; keep the filename on retitle. Heading `# RFC: Title`. Link the issue both
   ways, apply `rfc`, add an index row below.
3. Put **proof obligations before the design** for kernel changes: Lean definitions and theorems
   first, the Rust mirror, the vectors and mutants that tie them, what stays tested.
4. Only the owner accepts or rejects. Merging a draft is not acceptance. Record the decision and
   rationale in the dated decision log. Keep rejected and superseded records; link replacements both
   ways.
5. Implementation PRs use `Refs #N`, or `Closes #N` for the final delivered scope, and update the RFC's
   `implementation` field and index row in the same change. Split independent work into linked issues;
   do not keep a second backlog here.

Design grooming: a dated review file next to the RFC (`YYYY-MM-DD-<rfc>-grooming.md`) with a verdict
per claim (agree / disagree / generalize / tweak); see [Governance](../../GOVERNANCE.md).

## Front matter

| Field | Meaning |
|---|---|
| `rfc`, `title` | Filename stem and heading text. |
| `status` | `draft`, `accepted`, `rejected` or `superseded`. |
| `implementation` | `not-started`, `in-progress`, `partial`, `complete`, `removed` or `n/a`. Describes the agreed scope, not whether the document was merged. |
| `authors`, `created`, `updated` | Authors, drafting date, last material revision (`YYYY-MM-DD`). |
| `issue`, `milestone` | Tracking issue URL and milestone title; `null` when none. |
| `supersedes`, `superseded_by`, `blocked_on` | Lists of RFC IDs, or for blockers, issue URLs or owner questions. |

Front matter is authoritative for RFC status and implementation; GitHub is authoritative for issue
state and scheduling. `scripts/rfc_frontmatter.py` (part of `scripts/gate`) checks the values and
that each index row agrees with its file.

## Index

| RFC | Created | Decision | Implementation | Tracking issue |
|---|---|---|---|---|
| [Architecture, tiers and layers](2026-12-04-architecture-and-tiers.md) | 2026-12-04 | accepted | in-progress | [#8](https://github.com/deburr-dev/deburr/issues/8) |
| [Kernel claims, Lean first](2026-12-04-kernel-lean-first.md) | 2026-12-04 | accepted | partial | [#9](https://github.com/deburr-dev/deburr/issues/9) |
| [Local packs and pack trust](2026-12-04-local-packs-and-trust.md) | 2026-12-04 | accepted | partial | [#10](https://github.com/deburr-dev/deburr/issues/10) |
| [Pack format 1](2026-12-05-pack-format-1.md) | 2026-12-05 | accepted | complete | [#11](https://github.com/deburr-dev/deburr/issues/11) |
| [Diagnostics and the wire contract](2026-12-05-diagnostics-and-wire.md) | 2026-12-05 | accepted | complete | [#12](https://github.com/deburr-dev/deburr/issues/12) |
| [Checking Gripsack workspaces](2026-12-05-gripsack-workspaces.md) | 2026-12-05 | accepted | complete | [#68](https://github.com/deburr-dev/deburr/issues/68) |
| [Gripsack edit authority and lock-derived versions](2026-12-05-gripsack-edits-and-versions.md) | 2026-12-05 | draft | not-started | [#69](https://github.com/deburr-dev/deburr/issues/69), [#70](https://github.com/deburr-dev/deburr/issues/70) |
| [JSON, JSONC and YAML projections](2026-12-05-json-jsonc-yaml-projections.md) | 2026-12-05 | draft | not-started | [#29](https://github.com/deburr-dev/deburr/issues/29) |
| [Local JSON Schema import into pack format 1](2026-12-05-local-schema-import.md) | 2026-12-05 | draft | not-started | [#27](https://github.com/deburr-dev/deburr/issues/27) |
| [First-party version probes and project target versions](2026-12-05-first-party-version-probes.md) | 2026-12-05 | draft | not-started | [#25](https://github.com/deburr-dev/deburr/issues/25) |
