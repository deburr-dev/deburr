# 02 · Architecture

One rule, taken from gripsack 1.0's `docs/spec/architecture.md` and enforced with Tauten:
**every decision is a pure function over data, and every effect is a small port that only the
edge implements.** For a linter this is natural: parsing and checking are pure; the only effects
are reading files (configs and local pack files), probing a tool version and writing output.

Working names use the `deburr` prefix ([05-names.md](05-names.md)).

> **Updated 2026-12-04** for the owner decisions in [00](00-vision.md): no registry (D4), Linux
> x86_64 only (D3), Lean first (D5), local Buildbot (D6). Changes against the seed: no registry
> adapters or `Net`/`CacheDir`/`Clock` ports; the host edge has filesystem, version probe, local
> pack loading and hash check; `registry::{admit,select}` became `admit::{admit,select}` over local
> pack trust; the kernel is specified in plain Lean (not Aeneas-extracted) and tied to Rust by
> vectors; see [docs/spec/decisions.md](../spec/decisions.md).

## 1. Should this be a separate Rust binary?

**Yes: one repository, one binary, three surfaces** (CLI, LSP, machine contract), built from
library crates (not published before 1.0).

| Alternative | Verdict | Why |
|---|---|---|
| Library linked into `grip` | **No** | This is what was removed. gripsack 1.0 keeps a closed, exact third-party list per crate and a proof gate; four format parsers, a registry client and weekly data do not belong there. Pack cadence would again be welded to core cadence ([00](00-vision.md) §5.2) |
| LSP server only | No | CI, pre-commit, agents and gripsack need a batch command with an exit status |
| CLI only | No | Half the value is the underline while typing; packs already hold what hover and completion need |
| Separate CLI and LSP binaries | No | One install, one version, one set of packs. `deburr lsp` is a subcommand; the protocol logic is its own crate so the dependency stays out of the batch path |
| **CLI + LSP in one binary, crates on crates.io, JSON contract for hosts** | **Yes** | Each consumer takes the thinnest surface that serves it |

Who uses which surface:

- **People and CI**: the binary (static musl build, Linux x86_64 only, on GitHub Releases; no crates.io publication before 1.0).
- **Editors**: `deburr lsp` over stdio.
- **gripsack and other hosts**: the binary as a subprocess, `--format json` (§9). No linking.
- **Rust programs that want spanned config trees or in-process checks**: `deburr-syntax` and
  `deburr-engine` as libraries. Supported, but the JSON contract is the stable one before 1.0.

## 2. Crate and layer map (Tauten)

Eight crates. Tiers are Tauten's trust boundary (`kernel`, `core`, `edge`; TAU-T001, T002); layers
are the declared linear order inside them (TAU-T004). A crate may depend only on crates of the
same or an earlier layer, and dependencies point inward by tier.

```toml
# workspace Cargo.toml
[workspace.metadata.tauten]
layers = ["kernel", "syntax", "model", "engine", "lsp", "cli", "host", "main"]

[profile.release]
overflow-checks = true        # TAU-H001
```

| Crate | Tier, layer | Holds | May depend on (workspace) | Third-party (closed list, TAU-T003 `allowed-deps`) |
|---|---|---|---|---|
| `deburr-kernel` | `kernel`, `kernel` | Decisions, each mirroring a Lean module in `proofs/`: positions and spans, version order, version standing and verdict, severity layers and suppression, pack admission and selection, finding order, exit status (suggestion distance later) | none; `no_std` + `alloc` | none |
| `deburr-syntax` | `core`, `syntax` | One parser per format producing the common spanned `Tree`; syntax errors as data. No capability parameters | kernel | `toml`; `saphyr-parser` planned for YAML. Other parser dependencies require their own RFC; no KDL dependency through 1.0 |
| `deburr-model` | `core`, `model` | Pack reader and compiler, canonical pack bytes and digest, JSON Schema importer (later), `Diagnostic`/`Code`/`Report` as data, the rule table. No capability parameters. The trust decision itself is the kernel's `admit` | syntax, kernel | `sha2`, `serde`, `serde_json` (compiled-pack and wire frames only) |
| `deburr-engine` | `core`, `engine` | Ports (traits) with in-memory fakes; drivers: discover, resolve tool and version, check, fix; semantic rules | model, syntax, kernel | `thiserror`, `globset` (or hand-written matcher; M0 decides) |
| `deburr-lsp` | `core`, `lsp` | The language server as a sans-IO `tauten::machine::Machine`: `step(state, message) -> (state, commands)`. No transport | engine, model, syntax, kernel | `lsp-types`, `serde`, `serde_json` |
| `deburr-cli` | `core`, `cli` | clap types, one function per command, renderers (human, JSON, SARIF, GitHub annotations), exit mapping. Effects arrive as ports | lsp, engine, model, syntax, kernel | `clap`, `annotate-snippets`, `owo-colors`, `serde`, `serde_json` |
| `deburr-host` | `edge`, `host` | The real adapters: cap-std filesystem, XDG directories, process spawn for the version probe, local pack loading and sha256 check, the approvals file, stdio transport. **No network adapter** | engine, model, kernel | `cap-std`, `rustix`, `sha2` (decided per adapter as they land) |
| `deburr` | `edge`, `main` | `main`: builds the adapters and hands them to the commands. Embeds the packs | all | `clap` |

Also in the workspace: `fuzz/` (`deburr-fuzz`, `edge`), and `xtask`-style tooling only if Tauten
does not already cover the check (prefer `cargo tauten`).

What each boundary buys (a crate must earn its place):

- **kernel / everything.** The only crate translated to Lean. No dependency, no `String` in
  decision signatures, no exceptions to any profile rule (TAU-X004).
- **syntax / model.** Third-party parsers are confined to one crate that has one job, one fuzz
  surface and no knowledge of tools. It is independently useful (gripsack 1.0's
  `gripsack-manifest::syntax` solves the same problem for one file).
- **model / engine.** `deburr-model` has no port in scope, so compiling, admitting and importing a
  pack cannot touch the world: `deburr pack check` is pure by construction.
- **engine / host.** The engine cannot name `std::fs`, `std::net`, `std::process`, the
  environment or the clock (TAU-A001). Every effect is a port method, so every driver runs against
  fakes with faults injected.
- **cli / host.** Commands are core-tier, so they cannot depend on the edge crate (TAU-T002) and
  the layer order puts `host` after `cli` as well (TAU-T004). Only `main` builds adapters.
- **There is no `Net` port.** "Offline by construction" is a type-level fact: no engine signature
  can name the network, and the host crate has no network dependency. Stated with
  `#[effects(..)]` rows (TAU-F001) on the drivers.

Tauten adoption, as writfold did it (`AGENTS.tauten.md`, `tauten-baseline.json`):

- The workspace starts from `cargo tauten new`, so there is **no baseline to shrink**: the target
  is an empty `tauten-baseline.json` from the first commit, and it never grows (TAU-R001).
- `AGENTS.tauten.md` is the generated profile (TAU-R004 keeps it current); project rules go in
  `AGENTS.md`, which wins on conflict (writfold's rule).
- `effects = "required"` in `[package.metadata.tauten]` for `deburr-engine`, so a missing or wrong
  effect row is an error.
- Persisted shapes are declared (`[[workspace.metadata.tauten.persisted]]`, TAU-R005) when they
  land: the canonical pack bytes, the approvals file and the `diagnostics/v1` frame.
- `scripts/check_architecture.py` enforces the currently admitted subset of the third-party table
  per crate (including `tauten` for effect declarations), and reviews the locked graph by exact
  registry, package and version. New transitives fail closed even if the name is unfamiliar.
  This checks dependency admission, not the behavior of arbitrary Rust source. `cargo deny`
  separately checks advisories, licenses, bans and sources in the offline gate.

## 3. The kernel and its claims

**Lean first (D5).** The kernel is specified and proved in Lean 4 (`proofs/Deburr/*.lean`, plain
Lean, toolchain pinned in `proofs/lean-toolchain`) *before* the Rust is written. The Rust kernel
mirrors the Lean definitions function by function, and is tied back by (a) conformance vectors
generated from the Lean definitions (`proofs/vectors/kernel.txt`, regenerated and drift-checked by
`scripts/proofs`), (b) a replay test (`tests/lean_vectors.rs`), (c) mutation calibration
(`scripts/kernel_mutants.py`: every mutant of the Rust must fail the replay).

The claims, their Lean theorems and the Rust functions are in
[docs/spec/kernel.md](../spec/kernel.md). Summary of the modules (the seed's candidate IDs, adjusted):

| Module | Decision | Claim groups | Kind now |
|---|---|---|---|
| `position` | Byte offset ↔ (line, column), three column units | `POS-1..6` | `lean` + tested mirror |
| `span` | Containment, hull, disjointness | `SPAN-1..3` | `lean` + tested mirror |
| `version` | Parse and order versions; range membership and standing | `VER-1,2,4,5` | `lean` + tested mirror |
| `verdict` | `(kind, standing, base) → severity`; severity layers; suppression | `VRD-1..4`, `SEV-1..3` | `lean` + tested mirror |
| `exit` | Findings and flags → exit status | `EXIT-1..4`, L3 end to end | `lean` + tested mirror |
| `order` | Deterministic order of findings | `ORD-1..2` | `lean` + tested mirror |
| `admit` | Pack admission (pin / approval / refusal) and selection | `ADM-1..5`, `SEL-1..4` | `lean` + tested mirror |
| `suggest` | Bounded edit distance, best candidate | `SUG-1..2` | not started (issue) |

Differences from the seed: `registry::admit/select` became pack trust over local files (D4);
`VER` covers only the numeric dotted form (a suffix like `-rc1` is "not a version" and the verdict
treats the version as unknown) because that is what is specified and proved; `ORD` sorts, it does
not de-duplicate; digests and messages are `Nat` ranks in Lean and bytes in Rust.

**Honest scope.** This proves the specification of the decisions, and tests that the Rust agrees
with it on a fixed vector set. It does not prove the Rust. The follow-up is Charon/Aeneas
extraction of `deburr-kernel` with the sibling projects' proof tier (`cargo tauten proofs`), which
needs the kernel to stay in the Aeneas-translatable subset (owned data, `while` over `get`, no
closures; the kernel is already written that way). Parsers, pack tables, rendering and the LSP are
tested, not proved, and the site says so.

## 4. Key types

### 4.1 Spans and positions

```rust
// deburr-kernel
pub struct Span { pub start: u32, pub end: u32 }          // byte range, end exclusive; start <= end
pub struct LineIndex { starts: Vec<u32> }                   // byte offset of each line start
pub enum ColumnUnit { Utf8Bytes, Scalars, Utf16 }
pub struct Position { pub line: u32, pub column: u32 }      // 1-based in output, 0-based for LSP
```

- Byte offsets are the only stored form. Lines and columns are computed when rendering, in the
  unit the consumer needs: scalars for people, UTF-16 for LSP and SARIF.
- Files over 4 GiB are refused at the edge (`u32`), with a diagnostic.
- A `FileId` (index into the run's source table) lives beside a span in a `Diagnostic`, not
  inside `Span`, so kernel spans stay plain integers.

### 4.2 The common tree

Every format parses to one shape, so the rule walk is written once:

```rust
// deburr-syntax
pub struct Tree { pub root: NodeId, nodes: Vec<Node>, pub format: Format }
pub struct Node { pub kind: Kind, pub span: Span, pub entry: Option<Entry> }
pub struct Entry { pub key: KeyText, pub key_span: Span, pub whole: Span }   // `key = value` incl. trivia
pub enum Kind {
    Bool(bool), Int(i128), Float(FloatBits), Str(Box<str>), DateTime(Box<str>), Null,
    Array(Vec<NodeId>),
    Table { entries: Vec<NodeId>, header: Option<Span>, origin: TableOrigin },
}
pub enum Seg<'a> { Key(&'a str), Index(u32) }               // a path is a slice of segments
pub fn parse(format: Format, text: &str) -> (Tree, Vec<SyntaxError>);   // total; recovers
```

> **As built (#13, [D-0008](../spec/decisions.md)):** `Tree::node/children/get`, `TableOrigin` is
> `Root | Header | ArrayHeader | Inline | Implicit`, `Entry.whole` excludes trivia, table spans are
> the hull of header and entries, and `SyntaxError { code: "DBR-S001", message, span }`.

- **Every node has both ends**, including array members and inline-table entries (the old engine
  had neither).
- `parse` always returns a tree, possibly partial, plus errors: the LSP needs diagnostics on a
  file that is mid-edit. Recovery is per format and best-effort.
- TOML rejects duplicate keys as `DBR-S001`; there is no duplicate pre-pass or guarantee of two
  recovered entries. Keep legal repetitions when the format allows them. Reserve `DBR-S002` for
  forbidden duplicates identified structurally by a projection ([wire RFC](../rfcs/2026-12-05-diagnostics-and-wire.md)).
- **Format-specific shape is mapped by a projection, not hidden.** INI/gitconfig sections with
  subsections (`[remote "origin"]`) become nested tables with case-folding recorded on the key.
  ssh_config `Host`/`Match` blocks become an array of tables in file order (order matters: first
  match wins). Each format's projection is specified in its RFC and has its own fixtures.

### 4.3 Format parsers

| Format | Parser | Span source | Notes |
|---|---|---|---|
| TOML | `toml` crate's spanned document parser (`toml::de::DeTable::parse`), no serde | Spans on every key and value | The choice gripsack 1.0 already made (`docs/spec/manifest.md`, D-0004); `toml_edit` drops spans from its mutable document |
| JSON, JSONC, JSON5-lite | Hand-written recursive descent | Native | About 400 lines; comments and trailing commas are needed for zed/VS Code settings. `jsonc-parser` is the fallback |
| YAML | `saphyr-parser` event stream with markers → tree | Event markers | **To confirm in M0**: marker precision for flow collections and block scalars; anchors/aliases resolved with the alias span kept |
| INI / gitconfig | Hand-written | Native | Git's grammar is its own (subsections, continuation lines, `include`); do not adopt `gix-config`'s dependency closure for a reader |
| ssh_config | Hand-written line-directive parser | Native | Keyword case-insensitive, `=` optional, quoted arguments |
| RON, argument files | Parser design per format | To verify against real configs | Needed by gitui and bat in 0.3 |
| KDL | Not required through 1.0 | — | Zellij and Niri are outside release scope (D-0010) |
| tmux | Deferred | — | Command-language scope requires a separate RFC |

Checks on every parser, as tests and fuzz targets ([03](03-implementation-plan.md) §4): no panic;
all spans in bounds; `SPAN-1`/`SPAN-2`; for scalars, re-parsing `source[span]` gives the same
value; value agreement with a reference parser.

### 4.4 Packs

```rust
// deburr-model
pub struct Pack { pub id: PackId, pub revision: u32, pub tool: ToolInfo, pub coverage: Coverage,
                  pub files: Vec<FileDef>, pub digest: Digest }           // exists only via `admit`
pub struct FileDef { pub id: FileDefId, pub format: Format, pub matchers: Vec<PathPattern>, pub root: SchemaId }
pub enum Schema {
    Bool, Int { min: Option<i128>, max: Option<i128> }, Float, Str { format: Option<StrFormat> },
    Enum(Vec<Scalar>), Array { item: SchemaId },
    Table { keys: Map<KeyText, Field>, pattern: Option<SchemaId>, open: bool },
    AnyOf(Vec<SchemaId>), Free,
}
pub struct Field { pub schema: SchemaId, pub since: Option<Version>, pub removed: Option<Version>,
                   pub deprecated: Option<Deprecation>, pub secret: bool, pub doc: Option<DocId> }
pub fn admit(bytes: &[u8]) -> Result<Pack, Report>;        // parse, don't validate
```

- **Parse, don't validate**: a `Pack` exists only as the result of `admit`, so the walk never
  sees an unchecked rule (the old engine's `admission.rs` idea, kept; gripsack 1.0's rule for
  `Manifest`).
- Tables are **closed unless declared** `open` or `Free`. This is the opposite default to JSON
  Schema and the reason unknown-key detection works.
- `StrFormat` is a closed enum of named checks implemented in the engine (`color`, `duration`,
  `path`, `keybinding`, …). A pack that names a format this engine lacks is refused with
  "needs engine ≥ X" (`engine_min`).
- Pack diagnostics (a bad pack) carry spans into the pack's TOML, through the same tree and
  renderer. Pack authors get the product's own experience.

### 4.5 Rules and diagnostics

```rust
// deburr-model
pub struct Diagnostic { pub code: Code, pub severity: Severity, pub message: String,
                        pub file: FileId, pub primary: Option<Span>, pub labels: Vec<(Span, String)>,
                        pub notes: Vec<String>, pub help: Option<String>, pub fix: Option<Fix>,
                        pub standing: Standing }
pub enum Severity { Error, Warning, Info }
pub struct Fix { pub edits: Vec<(Span, String)>, pub applicability: Applicability }  // Safe | MaybeIncorrect
pub enum Standing { Verified, UnverifiedVersion, AssumedVersion }
```

Field names and meaning follow gripsack 1.0's `Diagnostic` (`docs/spec/cli.md`): stable code,
severity, message, primary byte span, labels, notes, at most one help.

Rule families (one table, `rules.toml`, from which `deburr explain` and the site's rule
reference are generated, as Tauten does with `docs/RULES.md`). Each rule states what decides it
and what it does not see.

| Family | Examples | Decided by |
|---|---|---|
| `DBR-S` syntax | S001 parse error (including TOML duplicates); S002 structurally identified forbidden duplicate (reserved); S003 invalid encoding | parser |
| `DBR-K` keys | K001 unknown key (did-you-mean); K002 unknown section | pack + `verdict` |
| `DBR-T` types | T001 wrong type; T002 value not in the allowed set; T003 out of range; T004 bad format | pack + `verdict` |
| `DBR-D` versions | D001 deprecated (with replacement fix); D002 needs a newer tool version; D003 removed in this version | pack + `version` |
| `DBR-X` semantic | X001 two keys that conflict; X002 a referenced file or theme not found (needs the `FsRead` port; skipped without it); tool-specific rules, e.g. ssh `Host *` placed before specific hosts | rules compiled into the engine, enabled by pack |
| `DBR-P` packs and versions | P001 version assumed; P002 pack not verified for this version (once per file); P003 unused suppression | engine |
| `DBR-I` internal | I001 internal error, reported, exit 2 | engine |

Semantic rules (`DBR-X`) are Rust in `deburr-engine` behind one trait, addressed by ID from packs.
There is no rule scripting in 1.0 (non-goal). A pack that references a rule ID this engine does
not have is handled by `engine_min`.

## 5. Ports and drivers

```rust
// deburr-engine: ports (traits). Real adapters in deburr-host; fakes in deburr-engine::port::mem.
pub trait FsRead     { fn read(&self, p: &RelPath) -> Result<Vec<u8>, FsError>; fn list(&self, p: &RelPath) -> …; }
pub trait Probe      { fn version(&self, bin: &BinName, form: ArgForm) -> Result<Vec<u8>, ProbeError>; }
pub trait PackSource { fn candidates(&self) -> Result<Vec<PackBytes>, FsError>; }  // embedded, local files; a registry later (post-1.0)
pub trait Approvals  { fn recorded(&self) -> Trust; fn record(&self, id: &PackId, digest: Digest) -> Result<(), FsError>; }

#[effects(FsRead, Probe)]                       // no network, no clock, no writes
pub fn check(req: &CheckRequest, packs: &PackSet, fs: &impl FsRead, probe: Option<&impl Probe>) -> CheckOutcome;
```

Pipeline of `check`, each stage a pure function over the previous stage's data:

```
paths ──discover──► files ──match──► (file, pack, FileDef) ──resolve version──► context
      ──parse──► Tree + syntax errors ──walk(pack)──► findings ──semantic rules──► findings
      ──severity/suppress──► Diagnostics ──order──► Report ──render──► text | JSON | SARIF | LSP
```

- **Discovery and matching.** Patterns use symbolic roots (`{config}`, `{home}`), resolved by a
  **layout**: `live` (XDG and `$HOME` on this machine), `home=DIR` (a directory that mirrors
  `$HOME`, which is what a gripsack `home/` tree and most bare dotfile repos are), `chezmoi`
  (`dot_` prefixes), `stow` (package directories). A layout is a path mapping and nothing else,
  which is how the linter supports dotfile managers without knowing them.
- **Unmatched files are skipped silently** (law L1). `--explain-skips` lists them.
- **Ambiguity** (several tools use `config.toml`): the path pattern decides; a bare
  `config.toml` with no recognizable directory is skipped unless `--tool` or `deburr.toml` says.
- **Inline suppression**: a comment directive in the format's comment syntax
  (`# deburr: allow K001 reason…`), with a required reason, as Tauten requires for `#[expect]`.
- **Protocols are machines** (Tauten profile, item 2): the LSP session (0.5.0) and the interactive
  pack-approval dialogue are `tauten::machine::Machine` implementations with recorded tapes
  replayed in tests.

## 6. The laws

Carried from `griplint-conformance` and stated as properties checked for **every pack on every
gate run** (`laws/`, [03](03-implementation-plan.md) §4):

| ID | Law |
|---|---|
| L1 | A file no pack matches produces no diagnostic and does not change the exit status |
| L2 | Content under a `free` node produces no diagnostic, whatever it contains |
| L3 | A tool version outside the pack's verified range, or unknown, never raises a severity and never fails a run by itself |
| L4 | For the same inputs (files, pack digests, versions, flags) the output is byte-identical |
| L5 | `check` performs no network access and writes nothing (by type, and by an e2e run in a sandbox with no network) |
| L6 | No input makes the process exit 0 without having checked what it reported checking: a crash or internal error is exit 2 with `DBR-I001` |
| L7 | The value of a key marked `secret` never appears in any output; its line is redacted in snippets |
| L8 | Every diagnostic's spans lie inside its file, and the primary span is the smallest node the finding is about |

## 7. Output formats

| Format | Flag | Notes |
|---|---|---|
| Human | default | `annotate-snippets` (the renderer gripsack 1.0's `docs/spec/cli.md` specifies): `error[CODE]: message`, ` --> file:line:column`, underlined source, `= note:`, one `= help:`. Colour when stderr is a terminal and `NO_COLOR` is unset. Footer names pack revisions, digests and versions |
| JSON | `--format json` | `deburr.diagnostics/v1`, §8. One object on stdout |
| SARIF 2.1.0 | `--format sarif` | For GitHub code scanning. `ruleId` = code, `region` with `charOffset`/`charLength` and line/column, `fixes` for safe fixes. Validated against the SARIF schema in e2e |
| GitHub annotations | `--format github` | `::error file=…,line=…,col=…::` lines for Actions without code scanning |
| LSP | `deburr lsp` | `publishDiagnostics` (UTF-16 ranges from `position`), hover (`doc`, `since`, source link), completion (keys and enum values valid for the resolved version), code actions (the `Fix`), `deburr.toml` and layout from the workspace root |

Exit status, the same contract as Tauten's CLI: **0** nothing at or above the fail level;
**1** findings; **2** could not run (usage, unreadable input, untrusted or refused pack, internal error).
`--fail-on warning|error` (default `error`).

## 8. The wire contract: `deburr.diagnostics/v1`

```json
{ "schema": "deburr.diagnostics/v1",
  "engine": "0.4.0",
  "packs": [ { "id": "helix", "revision": 14, "sha256": "…", "source": "embedded" } ],
  "files": [ { "path": "home/.config/helix/config.toml", "tool": "helix", "pack_revision": 14,
               "tool_version": "25.07", "version_source": "caller", "standing": "verified" } ],
  "diagnostics": [ { "code": "DBR-K001", "rule": "unknown-key", "severity": "error",
                     "message": "unknown key `scrollof` in [editor]",
                     "file": "home/.config/helix/config.toml",
                     "start": 31, "end": 39, "line": 4, "column": 1, "end_line": 4, "end_column": 9,
                     "labels": [], "notes": ["helix 25.07 · pack helix r14, verified 24.03–25.07"],
                     "help": "did you mean `scrolloff`?",
                     "fix": { "applicability": "maybe-incorrect",
                              "edits": [ { "start": 31, "end": 39, "text": "scrolloff" } ] },
                     "standing": "verified" } ],
  "skipped": 3,
  "summary": { "errors": 1, "warnings": 0, "infos": 0, "files_checked": 1 } }
```

- `code`, `severity`, `message`, `file`, `start`, `end`, `line`, `column`, `notes`, `help` have the
  names and meanings of gripsack 1.0's `--json` diagnostics, so `grip` can ingest them unchanged.
- `start`/`end` are byte offsets and authoritative; `line`/`column` are 1-based, columns in
  Unicode scalars.
- Additive changes keep `v1`. Removing or changing a field is `v2`, selected with
  `--format json=v2`, and both are served for one major version. The frame is a Tauten persisted
  shape and has a JSON Schema in `schema/diagnostics-v1.json`, checked in e2e.
- A request document may be given on stdin (`--request -`) so a host passes paths, a layout and
  tool versions without building a long command line:
  `{"schema":"deburr.request/v1","layout":{"home":"home"},"paths":["home"],"tool_versions":{"helix":"25.07"},"probe":false}`.

## 9. gripsack integration without bloating its core

gripsack's core learns **no linter vocabulary**: no `[linters]` table, no `lint=`, no pack concept.
Three levels, each complete on its own.

| Level | gripsack change | How it works |
|---|---|---|
| **0. A pinned tool** | None | Declare `deburr` as a normal GitHub release tool (use `github:deburr-dev/deburr@v0.1.0` to select the first prerelease explicitly). CI checks `grip lock --check` before `grip run -- deburr check …`. Gripsack pins and launches the asset and passes through the child's status. A plain `home=DIR` mirror is not a Gripsack workspace layout. |
| **1. A check before apply** | A **post-1.0 Gripsack RFC**, not a 1.0 hook | A generic hook could run a declared check before changes. Gripsack 1.0 hooks run **after** apply; they cannot prevent it. |
| **2. Diagnostics through `grip check`** | A separate Gripsack RFC | A host can eventually supply paths and known versions and consume `deburr.diagnostics/v1`. No pack concept or deburr-specific severity policy belongs in Gripsack. |

For the proposed Gripsack layout, use the selected environment's `plan.destinations`,
not a recursive scan of `home/`. Match packs by managed **destination** but read and
report byte spans at the **workspace source**. Skip tool trees and blocks the pack
cannot check as fragments. A link, copy or store object is never an edit target.
Resolve locked versions by exposed command in that environment, not by workspace
tool name. Absent or ambiguous commands and sources without a version stay unknown.
See the [integration RFC](../rfcs/2026-12-05-gripsack-workspaces.md) for the adapter
and refusal cases; these are not capabilities of today's `--version` binary.

Supervision rules gripsack already learned and should apply at levels 1 and 2 (CHANGELOG
"Bounded protocol supervision"): a deadline, stderr drained concurrently, exit 2 or a malformed
frame reported as "checker failed" (never as "clean", never as a blocked apply by default).

What is explicitly not done: linking `deburr-engine` into `grip`; shipping packs inside gripsack;
a gripsack-specific output format; gripsack supplying packs on deburr's behalf.

Levels 1 and 2 are decisions for gripsack's owner in gripsack's RFC process, after gripsack 1.0.
This project's obligation is only that level 0 works and the `v1` frame is stable.

## 10. Repository layout

```
Cargo.toml  rust-toolchain.toml  deny.toml  compose.yaml  docker/  .ci/pilot.json
AGENTS.md  AGENTS.tauten.md  tauten-baseline.json  tauten-persisted.lock
README.md  CONTRIBUTING.md  GOVERNANCE.md  SECURITY.md  CHANGELOG.md  LICENSE
crates/{deburr-kernel,deburr-syntax,deburr-model,deburr-engine,deburr-lsp,deburr-cli,deburr-host,deburr}/
packs/<tool>/pack.toml
packs/<tool>/fixtures/<case>/{<real basename>, expected.json, tool_version?}
packs/<tool>/oracle.toml              # image, versions, how to ask the real tool
laws/                                 # L1–L8 as tests over every pack
proofs/                               # claims.toml, claims.json, Lean project, mutants (cargo tauten init --proofs)
schema/                               # diagnostics-v1.json, request-v1.json, pack-v1.json
docs/spec/                            # one spec per component, gripsack 1.0 shape (purpose, code, interface, claims, errors, design)
docs/rfcs/                            # 0000-template.md, README.md (process + index)
docs/guide/                           # user documentation; the site is built from it
fuzz/  e2e/  scripts/                 # scripts/gate, proofs, kernel_mutants.py, release, labels.sh, ...
.agents/skills/{pack-author,pr,release}/SKILL.md
.github/                              # issue forms, PR template, CODEOWNERS; no workflows (D6)
```
