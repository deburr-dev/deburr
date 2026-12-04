# Decisions

Append-only log (`D-0001`, ...). Small choices live here; designs that are costly to reverse are
RFCs in `docs/rfcs/`. Owner decisions are marked **owner**.

## D-0001 (owner, 2026-12-04): name, scope, platform, no registry, Lean first, local-first CI, process

The seed design (`scratch/dotfiles-linter-design/`, left untouched) is superseded where it
disagrees with: name `deburr` and org `deburr-dev`, site on GitHub Pages (no `.dev` domain);
user-level dotfiles only; Linux x86_64 only; no registry before 1.0 (embedded packs, local pack
files trusted by pinned sha256 or recorded interactive approval, no network in `check`, a
ports-level seam for a post-1.0 registry); Lean-first kernel; local Buildbot qualification instead
of GitHub Actions; gripsack's GitHub process. Summary table in `docs/design/00-vision.md`.

## D-0002 (2026-12-04): the kernel is specified in plain Lean and tied to Rust by vectors

The seed proposed Charon/Aeneas extraction of `deburr-kernel` (tauten's proof tier). The owner's
instruction was Lean first, with the Rust mirroring the Lean definitions and differential/property
tests against them. Built as: hand-written Lean definitions and theorems (no Mathlib, no
container, `lake build` in seconds), a generator that evaluates them into `proofs/vectors/kernel.txt`,
a replay test, and calibration mutants. Aeneas extraction stays a follow-up (issue) because it would
upgrade "tested mirror" to "proved". Consequence: `proofs/claims.toml` (tauten's claim registry)
is not used yet; `cargo tauten check` runs without a `[gate]` proof record.

## D-0003 (2026-12-04): corrections found while building the kernel

- **POS-3 is byte-unit.** The seed said offset → position → offset round-trips "on scalar
  boundaries". Proved for the byte column; scalar and UTF-16 columns are proved monotone and bounded
  by the byte column (`POS-2`, `POS-6`) and covered by vectors, not by a round-trip theorem.
- **A version is numeric dotted only.** `1.2.3-rc1` is not a version; the verdict then treats the
  version as unknown (`assumed`), which can only keep or lower severity. Components must fit `u64`.
  Probe output needs extraction by the host before parsing.
- **`removed` is not weakened outside the verified range.** The seed table kept it an error above
  the range ("a removal is a fact about the tool"); now stated: only unknown key/section, wrong
  type and bad value weaken. `needs-newer` is likewise not weakened.
- **`ORD` sorts; it does not de-duplicate.** The sort key includes the message so the order is
  total; de-duplication is an engine concern.
- **Registry claims `REG-1..4` became `ADM-1..5` and `SEL-1..4`** over local pack trust. The new
  rule "a pin dominates approvals" has no counterpart in the seed.
- **Kernel arithmetic.** Under tauten's kernel profile `a / 2` is an error (TAU-N001); the binary
  search uses `checked_div`. All kernel code uses saturating/checked arithmetic and `get`.
