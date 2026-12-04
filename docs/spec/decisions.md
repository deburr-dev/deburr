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

## D-0004 (owner, 2026-12-04): the three draft RFCs are accepted

Accepted: [architecture, tiers and layers](../rfcs/2026-12-04-architecture-and-tiers.md) (#8),
[kernel claims, Lean first](../rfcs/2026-12-04-kernel-lean-first.md) (#9) and
[local packs and pack trust](../rfcs/2026-12-04-local-packs-and-trust.md) (#10). Their
implementation fields are unchanged; the tracking issues stay open until the work is delivered.

## D-0005 (owner, 2026-12-04): Q4, Q9 and Q10 settled as recommended

- **Q4 probing (#26):** probing the installed tool's `--version` is on by default for interactive
  use; off under `CI=true`, `--no-probe` and `--locked`; the resolved version and its source are
  always reported. Spike S7 still measures time and failure modes before 0.2.0 ships it.
- **Q9 local JSON Schema (#38):** yes, local files only, through the importer; a `$schema` URL is
  never fetched. Low priority.
- **Q10 positioning (#39):** no comparison claim is published (site or README) until the landscape
  is re-verified; differentiators to make real are tool and version awareness and closed-world by
  default.

## D-0006 (owner, 2026-12-04): first-party packs are the owner's tools (Q5)

First-party packs are the tools in the owner's dotfiles (helix, starship, atuin, tuicr, yazi,
lazygit, gh-dash, gitui, bat, tmux) plus the tools the owner uses at work, to be listed by the
owner. Every other tool is a community pack or Later, including alacritty, jj, mise, git and ssh
from the seed. Shell and editor scripts (fish, bash, nvim Lua) are out of scope. The rest of the
Q5 recommendation holds: a first-party pack aims for `derived` or `oracle` evidence; a pack whose
watcher stalls is shown as stalled and its verdicts weaken, with no nagging issues. The wave order
is in `docs/design/03-implementation-plan.md` §5.

## D-0007 (owner, 2026-12-04): first work tools

The owner's work dotfiles add three first-party packs: **strop** (`~/.config/strop/config.toml`,
TOML, 0.1), **Claude Code** (`settings.json`, JSON, 0.3) and **oh-my-posh** (`*.omp.json`, JSON,
0.3). The other work configs (atuin, bat, gh-dash, gitui, helix, lazygit, starship, tmux, tuicr,
yazi) were already first-party under D-0006; shell, fish, nvim and the bash prompt scripts stay out
of scope. More work tools will follow (#47).
