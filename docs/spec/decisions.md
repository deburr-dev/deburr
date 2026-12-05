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

## D-0008 (2026-12-05): the TOML tree and its span laws (#13)

`deburr-syntax` parses TOML into the common `Tree` (`docs/design/02-architecture.md` §4.2) over
`toml::de::DeTable::parse_recoverable` (`toml` 0.9, default features off, `parse` only: no serde, no
display). The third-party list of the crate is exactly `toml`. What building it settled:

- **S1, the TOML half.** One `Tree` serves TOML with no per-format walk: scalars, arrays and tables
  all carry a span, and every key and array member and inline-table entry has both ends. S1 stays
  open for JSON, YAML, gitconfig and ssh_config: those need their own parsers first (0.3.0).
  S2 (saphyr markers) is not touched by #13 and remains open.
- **The crate's table spans are not usable as they are.** For `[a.b]` the value span is the header
  text, for an implicit table (dotted key, or the path of a header) it is the key, for `[[a]]` the
  array has the span of the first header only, and after a syntax error the recovered tables can
  carry spans unrelated to their keys. The tree therefore rebuilds table spans: a section, inline
  or root table's span is the hull of its header (or braces, or the whole text for the root) and
  its entries; an implicit table's is the hull of its entries; an `[[a]]` array's is the hull of
  its items. `Entry.whole` is the hull of key and value and excludes trivia (comments, blank lines).
- **Span laws** (`crates/deburr-syntax/tests/toml/`): in bounds and on char boundaries; nested
  (key and value inside `whole`, a container's span contains each child's `whole`, the root is the
  whole text); disjoint (all key spans and scalar spans are pairwise disjoint; headers are pairwise
  disjoint; members of an array and entries of an inline table are pairwise disjoint); scalar round
  trip (parsing `source[span]` alone gives the same value, a key's text alone gives the same key);
  and `LineIndex::locate` agrees with a direct count in all three column units. **Honest limits:**
  sections are not required to be disjoint, because a table defined in several places
  (`[a]`, `[b]`, `[a.c]`) has an extent that interleaves with its siblings; the disjointness law
  is also checked only on input without syntax errors, since recovery is best effort. Nested and
  in-bounds hold for every input, broken or not (tested on mutations and noise).
- **These are syntax-tier tests over existing kernel types** (`Span::contains/disjoint/hull`,
  `LineIndex`). No kernel decision or claim was added or changed, so no Lean was written; `SPAN-1..3`
  and `POS-*` are what the tests lean on. Property tests use a dependency-free xorshift generator
  with fixed seeds (model-based documents, mutated corpus, noise), not `proptest`: the closed
  dependency list of the crate stays `toml` only.
- **Errors.** Every parser error, and an integer outside `i64` (which the TOML spec makes an error
  but the `toml` crate leaves to the deserializer), is a `SyntaxError { code: "DBR-S001", message,
  span }`. A duplicate key is rejected by the parser and arrives as `DBR-S001`: the architecture
  table's `DBR-S002` and "duplicate keys are kept as entries" cannot be had from this parser, so the
  duplicate-key rule is open for the engine/rules work. The `Code` type and the wire form of
  diagnostics belong to #12 and are not decided here (`SYNTAX_CODE` is a string constant).
- **Fixtures.** `tests/fixtures/owner/` holds the owner's helix, starship (home and work), atuin
  (config and theme) and tuicr configs, read first and free of secrets. `tests/fixtures/old/` holds
  the 190 TOML fixtures of the deleted griplint crate (`353d4500^`), 19 of them malformed on
  purpose. No strop user config exists on this machine, so none is included.

