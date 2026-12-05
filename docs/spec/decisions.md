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

## D-0009 (2026-12-05): use more than exit status for config oracles (S6, #53)

All fifteen inputs below are syntactically valid TOML. Each control made a non-default value
visible, so a successful `--help`, a version probe, or a parser that only read raw TOML cannot
explain the result. Each mutant changes just the control's key or its value. The classifications
apply to **these versions, commands and fields**, not every section or release of a tool.

| Binary and config field | Valid control | Typo (same value) | Wrong type (correct key) |
|---|---|---|---|
| Helix `hx` 25.07.1 (`a05c151b`), `[editor.statusline.mode]` | `normal = "S6HX"`: status line read `S6HX`. | `normla`: `Bad config: unknown field`, then prompted to continue with default config. | `normal = false`: `Bad config: invalid type`, expected a string; same prompt. Both rejected the config, **not** the editor session: after Enter the label was `NOR`; quitting exited 0 in all three cases. |
| Starship 1.27.0 (`f8e4e21`), `[character]` | `success_symbol = "S6STAR"`: printed `S6STAR`. | `succesz_symbol`: warned `Unknown key`, suggested `success_symbol`, printed `❯`. | `success_symbol = false`: warned `invalid type` (expected a borrowed string), printed `❯`. All exited 0. |
| Atuin 18.25.1 (`a4c2ee46`), root | `search_mode = "prefix"`: resolved value `prefix`, exit 0; `config check` also exited 0. | `search_mod`: warned `contains unrecognized settings`, resolved to `fuzzy`, exit 0. **Explicit** `config check` instead named the typo and exited 1. | `search_mode = [1]`: both commands failed to load client settings (deserialization of `search_mode`), exit 1; no resolved value. |
| tuicr 0.30.0, root | `mouse = false`: opened the synthetic file without enabling terminal mouse reporting. | `mous`: TUI status line warned `Unknown config key 'mous', ignoring`; mouse reporting enabled. | `mouse = "false"`: TUI warned `Config key 'mouse' must be a boolean; ignoring value`; mouse reporting enabled. All three rendered the file and exited 0 on `:q`. |
| strop 0.80.0, root | `tab_size = 7`: `strop config` reported `number 7` from `user`. | `tab_siz`: warned `unknown field`; reported `tab_size` 4, `default`. | `tab_size = "seven"`: warned `invalid type` (expected `usize`); reported 4, `default`. All exited 0. |

**Replay (Linux x86_64).** We used the installed executable for each tool, mounted read-only
in a new network-disabled Ubuntu container per input. No host home, repo, service socket or
session store was mounted. Config, the synthetic input file and any tool-created state existed
only on tmpfs. Use the actual `hx` ELF if the installation's `hx` is a launcher script. For
identification, the measured executable SHA-256 prefixes were `6b5a2cefe9d4` (hx),
`ffe0d199d030` (starship), `8e6a5004abc2` (atuin), `f7a272295b73` (tuicr), `8ea2af60b0cd`
(strop). The pinned base image must already be local.

```sh
# casebox TOOL ELF CONFIG_PATH TOML COMMAND
casebox() {
  docker run --rm -it --pull=never --platform=linux/amd64 --network=none \
    --read-only --cap-drop=ALL --security-opt=no-new-privileges --user=65534:65534 \
    --tmpfs /tmp:rw,nosuid,nodev,mode=1777 \
    --mount "type=bind,src=$(readlink -f "$2"),dst=/usr/local/bin/$1,readonly" \
    ubuntu@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 \
    env -i HOME=/tmp/h TERM=xterm-256color LANG=C.UTF-8 PATH=/usr/local/bin:/usr/bin:/bin \
    sh -ec 'mkdir -p "$HOME"; cd "$HOME"; mkdir -p "$(dirname "$1")";
            printf "%s\n" "$2" > "$1"; eval "$3"' sh "$3" "$4" "$5"
}
casebox starship "$(command -v starship)" .config/starship.toml \
  '[character]
success_symbol = "S6STAR"' 'starship module character'
```

Use the same call shape with the table's TOML (include the section header if shown):

- `hx`: `.config/helix/config.toml`; `hx -c .config/helix/config.toml`. Press Enter if it
  rejects the config, inspect the label, then `:q!` and Enter.
- `atuin`: `.config/atuin/config.toml`; `atuin config get --resolved search_mode` and,
  separately, `atuin config check`. No login, shell-history import or sync.
- `tuicr`: `.config/tuicr/config.toml`; `printf "test file\n" > sample.txt; tuicr --no-update-check --file sample.txt`.
  Read the first screen before `:q` and Enter. Mouse-on emitted `ESC[?1000h` in the PTY
  transcript; the control did not. A stderr-only oracle would miss the status-line warning.
- `strop`: `.config/strop/config.toml`; `strop config`.

For pack evidence, record the effective setting or visible fallback **and** the diagnostic
channel, not just the process status. A typo can defeat the requested setting even when the
program exits successfully. These observations inform pack defaults; they do not change a
kernel severity or establish a verified version range.

## D-0010 (owner, 2026-12-05): first-party tools through 1.0 (#47)

Prioritize the tools in the owner's actual setup, including **herdr, tuios, Helix,
strop, atuin and Flyline**. Zellij and Niri are not release targets; no milestone
through 1.0 requires KDL. Keep the five-pack 0.1 slice, then use the same TOML
reader for [herdr](https://github.com/deburr-dev/deburr/issues/71) and
[tuios](https://github.com/deburr-dev/deburr/issues/72).

Distinguish installation from fixtures. At the [personal dotfiles revision
inspected](https://github.com/tknawara/dotfiles/tree/8319bd8576aeecf94bb0a87216f3c055d2625261),
`configs/` includes Helix and atuin; `profiles/tools.ts` installs herdr and strop
but there is no tracked config for either or for tuios. Use pinned upstream
defaults unless a real user config is available; label the fixture's origin.
Flyline is used via `flyline` commands in `configs/shell/interactive.bash`.
The lock pins v1.11.0: its [settings guide](https://github.com/HalFrgrd/flyline/blob/bc658cff3919d6917986253be02ba1588a6843a3/README.md)
persists commands in `.bashrc`; its [settings example](https://github.com/HalFrgrd/flyline/blob/bc658cff3919d6917986253be02ba1588a6843a3/examples/settings.sh)
is shell code. No eligible data file was identified for this setup
([#73](https://github.com/deburr-dev/deburr/issues/73)). Skip these fragments;
do not source them or treat the optional JSONL history backend as configuration.

## D-0011 (2026-12-05): bounded version probes (#56, S7)

Probe once per matched tool per run, not per config file. The real commands below were
measured on Linux x86_64 from an unprivileged process in a network-disabled, read-only
container, with an empty tmpfs home, no stdin and a scrubbed environment. Elapsed time
includes spawn, combined stdout/stderr and wait, not Docker startup. “Warm” is the median
of five runs following one initial run; these are observations on one machine, not budgets.

| Program | Argument | Observed version or result | Initial / warm ms |
|---|---|---|---:|
| `hx` | `--version` | `helix 25.07.1` plus revision | 31.9 / 15.0 |
| `starship` | `--version` | `starship 1.27.0`; later lines include a date and a Rust version | 7.8 / 7.8 |
| `atuin` | `--version` | `atuin 18.25.1` plus revision | 13.9 / 6.9 |
| `tuicr` | `--version` | `tuicr 0.30.0` | 21.2 / 5.1 |
| `strop` | `--version` | `strop 0.80.0` | 26.9 / 6.4 |
| `yazi` | `--version` | `Version: 26.9.1` on the second line; also prints Rust version | 35.9 / 10.1 |
| `herdr` | `--version` | `herdr 0.9.5` | 18.2 / 3.4 |
| `tuios` | `--version` | `tuios version 0.10.1` plus backend and build facts | 43.5 / 14.4 |
| `gitui` | `--version` | `gitui 0.28.1` | 16.6 / 1.4 |
| `bat` | `--version` | `bat 0.27.0` plus revision | 7.7 / 3.4 |
| `lazygit` | `--version` | `version=0.67.0` in a metadata line also naming git 2.47.3 | 39.1 / 7.1 |
| `gh-dash` | `--version` | `gh-dash version dev`, ANSI art and a module version: do not infer a numeric binary version | 69.5 / 42.8 |
| `claude` | `--version` | `2.1.337 (Claude Code)` | 79.2 / 14.5 |
| `oh-my-posh` | `version` | `33.4.2` (upstream Linux release asset, not a local installation) | 7.1 / 7.0 |
| `tmux` | `-V` | `tmux 3.8` with the distribution's two runtime libraries | 12.0 / 4.9 |

The longest successful output was 278 bytes; no measured command needed the 2 s / 4 KiB
limits. A missing executable returned `ENOENT`; mounting the tmux ELF without its libraries
returned 127 with a loader error. Neither result provides a version. Do not scrape the first
number in arbitrary output: parse an identified upstream version field, then hand the entire
version token to the kernel parser. A failed, ambiguous, timed-out or over-limit probe leaves
the version unknown. D-0005 still controls when a probe is allowed. This spike does not
implement probing or authorize examining user configuration/history.

## D-0012 (2026-12-05): YAML events locate values but do not suffice for L8 (S2, #58)

**Decision: no marker-only YAML projection.** L8 requires not only an in-file span but
the smallest source node the finding is about. In a valid flow map the end event can point
at a comma instead of the closing brace. Even scalar ranges that decode correctly can
include another token. Keep `saphyr-parser` as a candidate event reader, not an authority
on exact byte ranges or an approved dependency. The projection in [#29](https://github.com/deburr-dev/deburr/issues/29)
needs to distinguish semantic events from source occurrences.

**Measurement.** Linux x86_64, rustc 1.98.0, [`saphyr-parser` 0.4.1](https://docs.rs/saphyr-parser/0.4.1/saphyr_parser/)
(crate SHA-256 `8af5472a0fd13242ab1e30a2ae6290d5b875a095dd17b21c26d01d556cf766bd`),
all 402 `in.yaml` files in the [yaml/yaml-test-suite data revision](https://github.com/yaml/yaml-test-suite/tree/6ad3d2c62885d82fc349026c136ef560838fdf3d).
Classify by the sibling `error` file, not by our parser's answer. All **308 valid** inputs
reached `StreamEnd` without error; all **94 invalid** inputs returned a `ScanError` with
an in-bounds mapped marker. This checks acceptance, not full event-stream conformance.

For the 308 valid inputs, **3,397/3,397 event ranges** sliced the original UTF-8 after
mapping both character indices through `char_indices()` plus EOF. For every scalar event
(keys included), parse that exact byte slice alone. Success means exactly one scalar node
with the same decoded string and no parse error; it does not establish equal tag, anchor
identity, numeric type or lexical minimality.

| Scalar style | Same decoded value / events |
|---|---:|
| Plain (includes implicit empty scalars) | 917 / 982 |
| Double quoted | 86 / 89 |
| Single quoted | 24 / 24 |
| Literal block | 54 / 55 |
| Folded block | 32 / 32 |
| **Total** | **1,113 / 1,182** (69 failures across 45 inputs) |

**Occurrence checks.** The suite provides input bytes and expected events, not a span oracle.
These half-open **byte** ranges were compared with the spelling in `in.yaml`; passing
examples are as important as failures:

| Cases | Expected source and observation |
|---|---|
| `R52L`, `7ZZ5` (nested and empty flow collections) | Pairing the start of the opening event with the end of its matching close gives `4..58`, `12..42`, `20..34` for `R52L`'s map, sequence and inner map. Each slice reparsed to the corresponding subtree. In `7ZZ5`, `28..30` and `37..39` select `[]` and `{}`. Block collection events can instead be empty. |
| `4ABK` (omitted values in flow) | One implicit empty scalar selects `39..40` (`,`). `MappingEnd` selects `55..56` (another `,`); its hull `0..56` fails to reparse. The closing `}` is `57..58`; `0..58` reparses. Stacking events is necessary but not sufficient. |
| `M29M`, `TS54`, `6FWR`, `D83L` (literal/folded, keep/strip, explicit indent) | `3..22`, `0..22`, `4..16`, and `2..34` / `36..68` respectively include the header and bodies and reproduce the decoded text. Counting characters in the *decoded* value would lose the header, folding and chomping. |
| `4WA9` (nested explicit indentation) | The event for `aaa`'s value includes `7..20`, ending with the **next key's two indentation spaces**. `7..18` selects the header and body only. Both slices decode alone to `"  xxx\n"`; the value **in the document** is `"xxx\n"`. Trimming cannot restore the enclosing indentation context. A correct lexical span and standalone semantic replay are different obligations. |
| `3GZX`, `X38W` (aliases, rebinding, annotated nodes) | In `3GZX`, `49..56` and `100..107` both spell `*anchor`, but refer to definition IDs 1 (`Foo`) and 2 (`Bar`). Each slice alone fails with unknown anchor. In `X38W`, `16..18`, `20..22`, `29..31` spell `*b`, `*a`, `*b`, referring to IDs 2, 1, 2. The scalar at `9..13` includes `&b b`; the value token is only `12..13`. Keep the alias occurrence, definition link, property and value-token ranges separately. |
| `H3Z8`, `8XYN` (Unicode), plus four CRLF controls | `H3Z8`'s `love ♥ and peace ☮` is characters `12..30`, bytes `12..34`. With LF→CRLF it is `13..31` → `13..35`. In `8XYN` `&😁 unicode anchor` shifts from chars `6..23` → bytes `6..26` to `7..24` → `7..27` with CRLF. In CRLF `M29M` the literal selects original bytes `3..29`, decodes to the same LF text. CRLF `X38W` retains all three alias ranges. These four derived files are **not** counted in the 402. Do not normalize line endings before computing offsets. |
| Invalid `4H7K`, `S4GJ`, `SR86` | First errors map to byte 16 (extra `]`), 12 (the `>` of a malformed block header), 24 (`*` after an anchor), respectively. A point is not the extent of an error token; the iterator need not emit every sound prefix node. No recovery precision claim. |

Use an original-byte lexical source map for delimiters, omitted-node insertion points,
tags/anchors, scalar tokens and block indentation, paired with document-scoped semantic
events. No `trim`, next-event-start heuristic, clamping or alias expansion can supply that
information in general. The crate's scanner module is private in 0.4.1. A supported token
API, a lossless reader, or an independently tested source-token pass is needed. Bounds,
standalone scalar replay and L8 are separate tests; POS/SPAN in Lean do not prove any
parser produces the right intervals.

**Replay** (Bash; Cargo, Python 3, curl, tar; run outside deburr). This bounded probe prints
original slices; do not feed it private configs. No project dependency, corpus copy, gate
or receipt is needed.

```sh
w=$(mktemp -d); cd "$w"
rev=6ad3d2c62885d82fc349026c136ef560838fdf3d
curl -fsSL "https://codeload.github.com/yaml/yaml-test-suite/tar.gz/$rev" | tar xz
suite=yaml-test-suite-$rev
cargo init --name s2 --vcs none -q
printf 'saphyr-parser = "=0.4.1"\n' >> Cargo.toml
cat > src/main.rs <<'RS'
use saphyr_parser::{Event, Parser};
fn main() {
    for f in std::env::args().skip(1) {
        let s = std::fs::read_to_string(&f).unwrap();
        let b: Vec<_> = s.char_indices().map(|(i,_)| i).chain([s.len()]).collect();
        println!("FILE {f}");
        for item in Parser::new_from_str(&s) {
            let (e,p) = match item { Ok(it) => it, Err(err) => {
                println!("ERROR {:?} {}", b.get(err.marker().index()), err.info()); break;
            }};
            let (i,j) = (p.start.index(),p.end.index());
            let r = b.get(i).zip(b.get(j)).map(|(&a,&z)| a..z);
            let raw = r.clone().and_then(|r| s.get(r));
            let mut rt = None;
            if let Event::Scalar(v,_,_,_) = &e {
                rt = Some(raw.is_some_and(|t| {
                    let mut nodes = Parser::new_from_str(t).filter(|x| !matches!(x,
                        Ok((Event::StreamStart | Event::DocumentStart(_) |
                            Event::DocumentEnd | Event::StreamEnd, _))));
                    matches!(nodes.next(), Some(Ok((Event::Scalar(w,_,_,_),_))) if w == *v)
                        && nodes.next().is_none()
                }));
            }
            println!("{e:?} {i}..{j} {r:?} {raw:?} rt={rt:?}");
        }
    }
}
RS
cargo build -q
find "$suite" -name in.yaml -print0 | while IFS= read -r -d '' f; do
  class=valid; test ! -f "${f%/*}/error" || class=invalid
  target/debug/s2 "$f" >> "$class.out"
done
# Counts: StreamEnd and ERROR by class; all events; failed scalar values by style.
grep -c '^StreamEnd' valid.out; grep -c '^ERROR Some(' invalid.out
grep -vc '^FILE ' valid.out; grep -c 'rt=Some(false)' valid.out
grep 'rt=Some(false)' valid.out | sed -E 's/.*", ([A-Za-z]+), .*/\1/' | sort | uniq -c
for id in H3Z8 8XYN M29M X38W; do
  python3 -c 'import sys;sys.stdout.buffer.write(open(sys.argv[1],"rb").read().replace(b"\n",b"\r\n"))' \
    "$suite/$id/in.yaml" > "$id.crlf.yaml"
done
target/debug/s2 *.crlf.yaml
# Reparse any byte oracle above: e.g. 4WA9's lexical block without next-key indentation.
dd if="$suite/4WA9/in.yaml" of=slice.yaml bs=1 skip=7 count=11 status=none
target/debug/s2 slice.yaml
```
