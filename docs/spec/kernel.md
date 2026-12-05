# Spec: `deburr-kernel`

Status: implemented (M0 foundation, 0.1 key suggestions). Lean specification and proofs first (`proofs/`), Rust mirror second.

## Purpose

Every decision the linter makes that must not be wrong lives here as a total function over plain
data: where a byte offset is, whether one tool version is older than another, how severe a finding
is for the version in use, what an inline directive does, what the exit status is, whether a pack
is trusted, which pack wins, which key to suggest. No IO, no panics, no dependencies, `no_std`.

## Code

`crates/deburr-kernel/src/{position,span,version,verdict,exit,order,admit,suggest}.rs`, each the mirror of
`proofs/Deburr/<Module>.lean`. Rule: change the Lean first, prove, regenerate vectors
(`scripts/proofs --write`), then change the Rust until `lean_vectors` passes.

## Claims

Each row has an axiom-audited theorem about the Lean specification and vector tests of its Rust
mirror. SPAN-1..3, VRD-1..4, SEV-1..2, EXIT-1..4 and end-to-end L3 also have proofs over the
Charon/Aeneas translation of the corresponding Rust functions (`proofs/Proofs/`). Other rows
do **not** yet have that link. See [the proof boundary and commands](../../proofs/README.md).

| ID | Claim | Lean theorem(s) (`proofs/Deburr/`) | Rust |
|---|---|---|---|
| POS-1 | Every offset (past the end clamps) maps to a position inside the document: line `< lineCount`, line `<=` offset, byte column `<=` offset | `Position.scan_bounds` | `LineIndex::locate` |
| POS-2 | Position is monotone in offset, in every column unit | `Position.scan_mono` | `LineIndex::locate` |
| POS-3 | offset → position → offset round-trips (byte unit); on line 0 the column is the offset | `Position.scan_toOffset` | `LineIndex::{locate, offset}` |
| POS-4 | An in-bounds span maps to an ordered pair of in-document positions | `Position.span_inside` | `LineIndex::locate` |
| POS-5 | A document without newline is one line, column = offset | `Position.no_newline_line0` | `LineIndex::locate` |
| POS-6 | Line does not depend on the unit; scalar column `<=` byte column; UTF-16 column `<=` 2 × byte column | `Position.scan_line_unit`, `scalar_le_byte`, `utf16_le_twice_byte` | `weight` |
| SPAN-1 | Containment is a preorder, antisymmetric | `Span.contains_{refl,trans,antisymm}` | `Span::contains` |
| SPAN-2 | `hull` is the least upper bound, well-formed, commutative | `Span.hull_{contains_left,contains_right,least,wf,comm}` | `Span::hull` |
| SPAN-3 | Non-empty disjoint spans do not contain one another | `Span.disjoint_not_contains` | `Span::disjoint` |
| VER-1 | Version order (`vle`) is reflexive, transitive, total; missing trailing components are zero | `Version.vle_{refl,trans,total}`, `append_zero` | `Version::le` |
| VER-2 | `v25.7`, `25.7`, `25.07`, `25.7.0` are one version; a suffix like `-rc1` is not a version (the old W10 bug as a theorem) | `Version.parse_v_prefix`, `w10_regression` | `Version::parse` |
| VER-4 | Standing: `verified` iff in range; `newer` iff above `hi`; `older` iff below `lo`; unknown is `assumed` | `Version.standing_{verified,newer,older}_iff`, `standing_none` | `standing` |
| VER-5 | Monotone: growing a newer version keeps it newer; shrinking an older one keeps it older; `since` unmet and `removed` are monotone in the version | `Version.{newer,older}_mono`, `sinceUnmet_anti`, `removedBy_mono` | `Version::{since_unmet, removed_by}` |
| VRD-1 | A `free` node yields no finding | `Verdict.judge_free` | `judge` |
| VRD-2 | Outside the verified range, table-dependent findings (unknown key/section, wrong type, bad value) are at most warnings | `Verdict.outside_at_most_warning` | `verdict` |
| VRD-3 (law L3) | No version standing raises a severity above the pack's own; in range or unknown equals the pack's | `Verdict.verdict_never_raises`, `verdict_verified`, `verdict_assumed` | `verdict` |
| VRD-4 | Syntax findings do not depend on version standing | `Verdict.verdict_syntax` | `verdict` |
| SEV-1 | Precedence CLI > inline > project > pack default | `Verdict.resolve_{cli,inline,project,default}` | `resolve` |
| SEV-2 | No layer changes or suppresses a syntax finding | `Verdict.resolve_syntax` | `resolve` |
| SEV-3 | A suppression is reported unused exactly when no finding it covers exists | `Verdict.mem_unused`, `covered_is_used` | `unused` |
| EXIT-1 | Status 0 iff the run completed and nothing is at or above the fail level | `Exit.exit_zero_iff` | `exit_status` |
| EXIT-2 | Status 2 iff the run could not complete; status is always 0, 1 or 2 | `Exit.exit_two_iff`, `exit_le_two` | `exit_status` |
| EXIT-3/4 | More findings never lower the status; a stricter fail level never raises it | `Exit.exit_mono_{findings,level}` | `exit_status` |
| L3 end to end | With the default fail level, a version outside the verified range never fails a run by itself | `Exit.outside_range_never_fails` | `verdict` + `exit_status` |
| ORD-1 | Finding order is a function of the multiset of findings, not of discovery order | `Order.sort_perm_invariant`, `sort_idempotent` | `sort_keys` |
| ORD-2 | Sorting loses and invents nothing, and the result is ordered | `Order.sort_perm`, `sort_sorted` | `sort_keys` |
| ADM-1 | A local pack is admitted only if its digest is pinned or exactly approved | `Admit.admitted_is_trusted` | `admit` |
| ADM-2 | A pin dominates approvals: a non-pinned digest for a pinned id is never admitted | `Admit.pin_dominates` | `admit` |
| ADM-3 | An incompatible pack (format or engine) is refused whatever the trust | `Admit.incompatible_refused` | `admit` |
| ADM-4/5 | A pinned digest is admitted without asking; no pin and no approval means "needs approval", never silent admission | `Admit.pinned_admitted`, `untrusted_needs_approval` | `admit` |
| SEL-1..4 | Selection returns a member that nothing outranks, is `none` iff there are no candidates, is unique, and does not depend on candidate order | `Admit.select_spec`, `select_none_iff`, `select_unique`, `select_perm` | `select` |
| SUG-1 | A suggestion is a candidate of minimum distance within the inclusive limit; ties choose the lexicographically smallest UTF-8 byte sequence. No result iff all candidates are out of range; reordering or duplicating candidates cannot change the answer. | `Suggest.suggest_iff`, `suggest_none_iff`, `suggest_congr` | `suggest` |
| SUG-2 | Distance is zero iff keys are equal; the bounded result is exactly the distance iff it meets the limit. | `Suggest.distance_zero_iff`, `bounded_iff` | `bounded_distance` |

## Interface

Plain `pub fn`s and `Copy`/`Clone` data. Offsets and spans are `u32` (files over 4 GiB are refused
at the edge, `LineIndex::new` returns `None`). Version components are `u64`; a larger component
makes the string not a version (`parse` is `None`). Digests are `[u8; 32]` ordered big-endian.

## Errors

None: every function is total. Out-of-range inputs have defined results (an offset past the end is
the end; a line past the last is the end of the document).

## Design notes

- Kinds that depend on the pack covering the tool version (`UnknownKey`, `UnknownSection`,
  `WrongType`, `BadValue`) are the only ones weakened outside the verified range. `Removed` stays
  an error above the range (a removal is a fact about the tool, not a gap in the table).
- Pack trust replaces the registry of the seed design: embedded packs are trusted by the build;
  local packs by a pinned sha256 in config or a recorded interactive approval. See
  `docs/design/01-definitions-freshness.md` §6.
- Suggestions use Levenshtein distance on UTF-8 bytes: insert, delete and substitute each cost
  one. No case folding, normalization, transposition discount or implicit length cutoff. The
  caller sets the maximum distance. Rust evaluates only a diagonal band of the recurrence and
  reuses its two rows across candidates.
- Extraction covers selected decision functions, not the whole kernel ([#24](https://github.com/deburr-dev/deburr/issues/24)).
  Message ordering and digest ordering are modelled as `Nat` in Lean.
