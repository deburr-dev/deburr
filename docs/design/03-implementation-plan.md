# 03 · Implementation plan

> **Updated 2026-12-04** for the owner decisions in [00](00-vision.md). Changes: no registry, so
> the 0.4.0 milestone is now "local packs and pack trust"; Lean-first kernel (M0 delivered it);
> Linux x86_64 only; local Buildbot qualification instead of GitHub Actions (§6); project-level
> tools dropped. Status of M0 is at the top of §2.

Milestones are release versions, as in tauten (`0.1.0`, `0.2.0`, …, `Later`). No dates: "Do not
invent a release or due date" (gripsack `GOVERNANCE.md`). Each milestone has a goal, an order, an
exit and non-goals, in the style of gripsack's milestone descriptions. Sizes are relative
(S/M/L), not estimates of time.

## 1. Order of work at a glance

| Milestone | Goal | Ships |
|---|---|---|
| **M0** (no release) | Settle the design questions that code can settle; **kernel specified and proved in Lean, mirrored in Rust** | Repository, gate, Lean proofs, `deburr-kernel`, draft RFCs, decision records |
| **0.1.0** | A useful TOML linter for five tools, with exact spans | CLI, human + JSON output, embedded packs |
| **0.2.0** | Version-aware verdicts and machine-fed packs | `since`/`removed`, version resolution, JSON Schema importer, watcher v2 |
| **0.3.0** | The formats used by the owner's dotfiles | JSON/JSONC, YAML, RON and argument files; layouts; SARIF; pre-commit |
| **0.4.0** | Local packs and pack trust | `[[pack]]` in `deburr.toml`, pinned hashes, interactive approval, `--locked` |
| **0.5.0** | In the editor | `deburr lsp`, `--fix` |
| **0.6.0** | Trust in the tables | Oracle qualification, corpus ratchet, status page; gripsack level 0 documented and exercised |
| **0.7.0–0.9.x** | Breadth and hardening | Semantic rules, demand-driven formats and packs, fuzz campaign, performance budgets |
| **1.0.0** | Frozen contracts | See §7 |

There is no registry (D4). Freshness is delivered by engine releases, with the new pack model and
watcher in place ([01](01-definitions-freshness.md) §9); 0.4.0 lets a user supply a pack under a
hash gate. A registry would be a post-1.0 RFC.

## 2. M0: the spike

**Status.** Delivered: repository and gate (`scripts/gate`), the Lean proofs of the kernel
(`proofs/`, 285 theorems, axiom-audited), `deburr-kernel` mirroring them with a 6862-vector replay
and 24 calibrated mutants, tauten workspace with an empty baseline, the process files, Buildbot
registration. S5 is answered differently from the seed: the kernel is *specified* in plain Lean and
tied to Rust by vectors; Aeneas extraction of the Rust is a follow-up (it works on the same code
shape). S1-S4, S6, S7 (parsers, importer, per-tool behaviour, probing) are open issues in M0/M1.

A spike is justified only where it settles a design question. These are the questions; each ends
as a decision record in `docs/spec/decisions.md` or a line in an RFC.

| # | Question | How it is settled | Already known |
|---|---|---|---|
| S1 | Does one `Tree` shape serve TOML, JSON, YAML, gitconfig and ssh_config without a per-format walk? | Parse one real file of each; write the helix and git walks against the same `Tree` | TOML spans are settled: gripsack 1.0 uses `toml::de::DeTable::parse` for spans on every key and value (`docs/spec/manifest.md`) **TOML half answered (#13, D-0008):** one `Tree` holds the owner's helix, starship, atuin and tuicr files with every span law; the `toml` crate's own table spans needed rebuilding. Open for JSON, YAML, gitconfig, ssh_config |
| S2 | Are `saphyr-parser` markers precise enough for flow collections, block scalars and aliases? | Span round-trip test on the yaml-test-suite | Unknown |
| S3 | Can the pack authoring form express the 23 old packs plus `language-server.*`, unions with enums, and array item types, and stay as short as the old one? | Port helix, starship, alacritty by hand; count lines | Old helix pack: 116 lines |
| S4 | How much of starship's and jj's published JSON Schema does the importer subset cover, and what is dropped? | Run a throwaway importer; list dropped constructs | starship's schema is 180 KB; the old hand-written pack covered a fraction of it |
| S5 | Can the kernel be specified and proved first, with the Rust kept honest? | **Answered:** plain Lean definitions and theorems, generated vectors, replay test, mutants. Aeneas extraction of the Rust is the follow-up | Tauten's profile lists the Aeneas limits; the kernel follows them |
| S6 | What does each first-wave tool do with an unknown key? (The "ignores/warns/rejects" column drives priority and the oracle design) | Run each tool in a container with a typo'd config | helix `InlineDiagnosticsConfig` is `deny_unknown_fields` (old pack comment) |
| S7 | Is probing acceptable as a default? | Measure: time and failure modes of `--version` for ten tools | Owner decision Q4 |

Exit of M0: the old helix fixture set (29 files) passes on the spike with **byte spans**; RFCs
drafted for (1) architecture and tiers, (2) pack format 1, (3) freshness and local packs,
(4) diagnostics and the wire contract; the owner has picked a name.

## 3. Milestones in detail

### 0.1.0: one format, five tools, exact spans

- **Start here, in order:** `cargo tauten new` workspace with the eight crates and layers →
  `deburr-syntax` TOML → `Tree` and span laws → `deburr-model` pack admission → `deburr-engine`
  walk (K001, K002, T001, T002, D001, S001) → kernel `position`, `suggest`, `order`, `exit` →
  human and JSON renderers → `deburr check`, `deburr explain`, `deburr packs list`.
- **Packs:** helix, starship, atuin, tuicr and strop (D-0006/7). Port the first four from their old
  packs and fixtures; generate strop's pack from its source and exercise a real strop config.
- **First Gripsack use:** package one static musl archive with an inferable command. Keep the
  first-release read-only plan adapter ([#68](https://github.com/deburr-dev/deburr/issues/68))
  separate from lock-sourced versions (0.2) and source-only editing (0.5). The later example in
  Gripsack's own repository is not a prerequisite for invoking the first release.
- **Port, do not rewrite, the test corpus:** the 473 fixture files at `353d4500^` are MIT and the
  owner's. Their `expected.json` is regenerated with byte spans and reviewed once.
- **Exit:** the five packs pass their fixtures and laws L1, L2, L4, L6, L8; `cargo tauten check`
  passes with an empty baseline; the kernel claims are `lean`-proved already (M0); a static musl
  x86_64 binary is published on GitHub Releases (no crates.io before 1.0).
- **Not in this milestone:** versions beyond "one verified range", any network code, LSP.

### 0.2.0: version-aware

- Per-key `since`/`removed`/`deprecated`; kernel `version` and `verdict` with their claims.
- Version resolution: flag, `deburr.toml`, probe (per the Q4 decision), unknown.
- In a Gripsack environment, join lock entries by exposed command, not workspace tool name;
  a missing or versionless provider is unknown ([#70](https://github.com/deburr-dev/deburr/issues/70)).
- `deburr pack import` (JSON Schema subset), re-derivation of starship and addition of yazi.
- Watcher v2 (`scripts/packs_watch`, run weekly on the local machine; opens bot PRs and per-pack issues with `gh`): schema regeneration PRs, source-diff issues, verified-range
  bump PRs ([01](01-definitions-freshness.md) §8).
- **Exit:** law L3 holds for every pack; a pack regenerated from a schema is byte-identical in CI;
  the watcher has run for two weeks without opening an issue for an unchanged surface.

### 0.3.0: more formats, more places to run

- JSON/JSONC and YAML parsers; RON for gitui and the argument-file format for bat.
- Packs: lazygit, gh-dash, gitui, bat, Claude Code settings and oh-my-posh (D-0006/7).
  Git and ssh are not first-party targets unless the owner adopts them.
- Layouts: `live`, `home=DIR`, `chezmoi`, `stow`. Inline suppressions with reasons.
- SARIF, GitHub annotations, a `pre-commit` hook definition, a GitHub Action wrapper.
- **Exit:** `deburr check --layout home=…` on both owner dotfiles repositories has zero false
  positives, each earlier one a fixture ([#59](https://github.com/deburr-dev/deburr/issues/59)).

### 0.4.0: local packs and pack trust

- `[[pack]]` entries in `deburr.toml` and `--pack FILE`; sha256 pinning; the `PackSource` and
  `Approvals` ports with the host adapters (file read, hash, approvals file in the XDG state
  directory); interactive approval as a machine with recorded tapes; `--locked`.
- Kernel `admit` and `select` are already proved (M0); this milestone wires them and makes the
  output carry pack id, revision, digest and source.
- **Exit:** laws L5 (sandboxed e2e with no network) and the `ADM-*` behaviours in e2e: an
  unpinned pack in a non-interactive run is exit 2, a changed digest for a pinned id is refused
  even if previously approved, a refusal leaves the embedded pack selected.
- **Not in this milestone:** any registry, signing, network, `packs update` (D4).

### 0.5.0: editor

- `deburr-lsp` machine: diagnostics, hover, completion, code actions; tapes replayed in tests.
- `--fix` for `Safe` fixes; `--fix --unsafe` for `MaybeIncorrect`.
- Never edit a Gripsack destination, including a copy that looks like an ordinary file;
  source-only routing or refusal is required before enabling fixes ([#69](https://github.com/deburr-dev/deburr/issues/69)).
- Editor setup pages for Helix, Neovim and strop ([#60](https://github.com/deburr-dev/deburr/issues/60)).
- **Exit:** editing a helix config in Helix shows diagnostics from `deburr lsp` with correct
  ranges on a line containing non-ASCII text (`POS-*` in practice).

### 0.6.0: trust in the tables

- Oracle qualification (`packs/<tool>/oracle.toml`): pinned container images with real tool
  binaries across each pack's verified range; weekly and on pack PRs for that tool.
- Corpus ratchet: a list of public dotfiles repositories pinned by commit, fetched in a job (not
  vendored); findings are snapshotted; a PR that adds findings on the corpus must classify each
  as a true positive or fix it.
- Status page generated from the snapshot index: tool, verified range, evidence tier, last moved.
- gripsack level 0 written up and exercised in gripsack's own example workspace; the level 1 and 2
  RFCs offered to gripsack ([02](02-architecture.md) §9).
- **Exit:** every first-party pack shows `derived` or `oracle`, or is listed as `reviewed` with
  its reason.

### 0.7.0–0.9.x: breadth and hardening

- Further semantic rules (`DBR-X`) and packs for tools the owner uses. Zellij, Niri and KDL are not deliverables through 1.0 (D-0010).
- Fuzz campaign on every parser and on pack loading; fixes become corpus entries.
- Mutation testing of `deburr-engine` and `deburr-model` to a recorded score.
- Performance and size budgets measured and gated (targets to confirm by measurement: a 200-file
  `~/.config` in under 100 ms warm; static binary under 10 MB with the snapshot embedded).
- `deburr doctor` local cross-check, if still wanted ([01](01-definitions-freshness.md) §8).

## 4. Testing, conformance, fuzzing and proofs

House rule adopted from gripsack's AGENTS.md: *an artifact stays only if it is a machine-checked
proof, a test guarding user-visible behaviour, or a counterexample finder that caught a real bug.
No committed logs, receipts or checkers of checkers.*

| Layer | What | Where | Gate |
|---|---|---|---|
| **Proofs** | Kernel claims ([02](02-architecture.md) §3, [spec](../spec/kernel.md)) as Lean theorems; axioms limited to Lean's three; no `sorry`; generated vectors replayed against the Rust, with mutants of the Rust that must fail the replay. Later: theorems over the Aeneas translation | `proofs/`, `scripts/proofs`, `scripts/kernel_mutants.py` | `proofs` (required for release) |
| **Laws** | L1–L8 as property tests run against **every pack**, with generated inputs where the law is universal (L2: random content under each `free` node) | `laws/` | `gate` |
| **Pack fixtures** | Per tool, the minimum set (clean, typo-key, wrong-type, bad-choice, free-form, unknown-section, version-older, version-newer, ignored-file, parse-error) plus one per quirk. `expected.json` is `diagnostics/v1`. Files keep their real basename | `packs/<tool>/fixtures/` | `gate` |
| **Parser conformance** | toml-test, JSONTestSuite, yaml-test-suite; value agreement with a reference parser (differential); span laws: in bounds, nested, disjoint, scalar round-trip | `crates/deburr-syntax/tests/` | `gate` |
| **Rule table** | Every code has a fixture whose rendered text and JSON are checked exactly (gripsack claim `CLI-2`); `docs` drift check regenerates the rule reference and compares | `e2e/`, `gate` | `gate` |
| **e2e** | The real binary: exit statuses, `--format` outputs validated against `schema/*.json` and the SARIF schema, sandbox with no network (L5), local-pack trust cases (0.4), LSP tapes (0.5) | `e2e/` | `gate` |
| **Oracle** | Packs versus real tool binaries | `packs/<tool>/oracle.toml`, images pinned by digest | weekly + on touching PRs; not required for merge |
| **Corpus** | Real public dotfiles, pinned | job-fetched | weekly + on demand; ratchet |
| **Fuzzing** | One libFuzzer target per parser, one for pack loading, one for the importer. Invariants: no panic, span laws, `check` deterministic | `fuzz/` | manual local run; findings become regression fixtures |
| **Mutation** | `cargo mutants` on the pure crates, as tauten does for its analysis crate | compose service `mutants` | before release |
| **Tauten** | `cargo tauten check`: tiers, layers, closed dependency lists, no ambient authority in kernel/core, no `unwrap`/indexing/unchecked arithmetic, exhaustive matches, typed errors; empty baseline | `scripts/gate` | `gate` |
| **Supply chain** | `cargo deny` (licences, advisories, bans: no `openssl`, `native-tls`, and no network client crate before 1.0), `cargo audit` | `deny.toml` (M1), `scripts/gate` | `gate` |

Diagnostic quality is a tested property: a false positive reported by a user is closed only with
a fixture that reproduces it.

## 5. Which tools first, and why

Criteria, in order: (1) the tool is commonly configured by hand; (2) the tool is **silent or
quiet** about mistakes, so the linter adds the most; (3) a machine-readable or self-describing
source exists, so the pack can reach `derived` or `oracle`; (4) an old pack and fixtures exist.

First-party packs are the owner's own tools (owner decision D-0006, 2026-12-04): the configs in the
owner's dotfiles, plus the tools used at work once the owner lists them. Everything else is
community or Later. The criteria above order the waves inside that list.

| Wave | Tool | Files | Format | Upstream truth | Old pack | Notes |
|---|---|---|---|---|---|---|
| 0.1 | helix | `config.toml`, `languages.toml` | TOML | source (serde structs), book | yes (reference pack) | Strict tool: best oracle; reference fixtures |
| 0.1 | starship | `starship.toml` | TOML | published JSON Schema per tag | yes (partial) | First `derived` pack; large surface |
| 0.1 | atuin | `config.toml`, `themes/*.toml` | TOML | annotated default `config.toml` | yes | Warned on unknown keys in normal loading at 18.25.1; explicit config check rejected them (D-0009) |
| 0.1 | tuicr | `config.toml` | TOML | source | yes | Small surface |
| 0.1 | strop | `config.toml` | TOML | our own source (`docs/editor.md`) | no | Work tool (D-0007); the owner's own editor, so its pack can be generated from strop's source and reach `oracle` cheaply |
| 0.2 | yazi | `yazi.toml`, `theme.toml` | TOML | published JSON Schemas | yes | Importer coverage |
| 0.2 | herdr | `config.toml` | TOML | upstream versioned configuration reference and defaults | no | Owner priority; [#71](https://github.com/deburr-dev/deburr/issues/71) |
| 0.2 | tuios | `config.toml` | TOML | upstream config docs and parser | no | Owner priority; [#72](https://github.com/deburr-dev/deburr/issues/72) |
| out of scope at v1.11.0 | Flyline | `configs/shell/interactive.bash` | Bash, not a pack input | upstream settings commands | no | No standalone settings file identified in this setup (D-0010); revisit if its input changes |
| 0.3 | lazygit | `config.yml` | YAML | JSON Schema (upstream) | no | YAML path |
| 0.3 | gh-dash | `config.yml` | YAML | docs/source | yes | YAML path |
| 0.3 | gitui | `key_bindings.ron`, `theme.ron` | RON | source | no | Needs a RON parser with spans |
| 0.3 | bat | `config` | argument file | `bat --help`, man page | no | Needs an argument-file parser |
| 0.3 | Claude Code | `settings.json` | JSON | SchemaStore JSON Schema | no | Work tool (D-0007); `derived` through the importer |
| 0.3 | oh-my-posh | `*.omp.json` | JSON | upstream JSON Schema (`themes/schema.json`) | no | Work tool (D-0007); `derived`; the file names its own `$schema`, which is never fetched |
| later | tmux | `tmux.conf` | tmux command language | man page; `tmux -f FILE` as oracle | no | A command language, not data: hardest parser |
| pending | more work tools | — | — | — | — | The owner will add more (#47) |
| not first-party | alacritty, jj, mise, git, ssh, zed, gh, zellij, niri, others | | | | some | Community packs; first-party only if the owner adopts the tool |
| out of scope | fish, bash, nvim (Lua) | | scripts | | | Code, not configuration: shellcheck, `fish --no-execute`, luacheck own these |
| out of scope (D2) | ruff, zola, git-cliff, mise project files | | | | | Project-level: not user dotfiles |

## 6. CI and release (local-first, owner decision D6)

Model: **gripsack's**, per `SHARED-BUILDBOT-CI-PLAN.md`: local Buildbot qualification is the
standing acceptance authority; GitHub holds source, issues, RFCs, release uploads and Pages. No
GitHub Actions workflows. Signing is not required before 1.0 and must never serialize development;
releases are unsigned, with SHA-256 checksums (`docs/RELEASING.md` says so plainly).

| Where | What | Entry |
|---|---|---|
| Developer machine | The whole gate: fmt, clippy `-D warnings`, build, tests, `cargo tauten check`, Lean proofs and vector drift, kernel mutants, RFC front matter, docs checks | `scripts/gate` (`scripts/gate --fast` skips mutants) |
| Buildbot (`ci-infra`, project `deburr`, builder `deburr-linux-x64-pilot`) | The same gates in a fresh committed checkout inside the pinned worker image, as `.ci/pilot.json` lists: `test`, `proofs`, `tauten`, `package` | `python3 scripts/local_ci.py <gate>`; compose services in `compose.yaml` |
| Owner, by hand | Tag, upload to GitHub Releases, close the milestone | `docs/RELEASING.md`, `scripts/release` |
| GitHub Pages (site repo) | Upload of a locally built static site | not this repository |
| Weekly, local | The upstream drift watcher (from 0.2.0): opens bot PRs and per-pack issues | `scripts/packs_watch` (planned) |

Release flow (adapted from tauten's AGENTS.md and gripsack's release skill):

1. Milestone issues are closed on `main` and gated. Unfinished ones move to the next milestone or
   `Later` with a note.
2. Version bump and CHANGELOG section in one commit.
3. Run `scripts/gate` and the Buildbot `deburr` candidate on that exact commit. Never tag a commit
   that has not passed both.
4. `scripts/release prepare` builds the static x86_64-unknown-linux-musl binary and checksums from
   the gated commit; the owner (or an agent on request) tags and uploads with `gh release create`.
5. Check an install by hand: download, verify the SHA-256, run `deburr --version`.
6. Close the milestone.

Versioning: pre-1.0 semver; all crates share one version. Pack format and the diagnostics frame
each carry their own integer.

Distribution: GitHub Releases, Linux x86_64 static musl only. No crates.io before 1.0, no
Homebrew, no macOS or aarch64 (D3). gripsack users declare it as a pinned tool.

## 7. What 1.0.0 means

Frozen and versioned, each with a schema file and a compatibility test that reads the previous
version's output:

- the CLI (commands, flags, exit statuses 0/1/2);
- `deburr.diagnostics/v1` and `deburr.request/v1`;
- pack format 1 and the compiled-pack codec;
- the local-pack trust rules (`[[pack]]` pins, approvals file format);
- the rule codes (a code is never reused; a retired code stays documented);
- `deburr.toml`.

And, as exit criteria:

- laws L1–L8 hold for every first-party pack;
- kernel claims of [02](02-architecture.md) §3 are `lean`-proved and the Rust is tied to them by
  the gate; ideally also proved over the Aeneas extraction of the Rust (follow-up);
- every first-party pack is `derived` or `oracle`, or named as `reviewed`;
- the corpus false-positive count is zero or each remaining one is an open, labelled issue;
- the site describes only exercised capabilities (writfold's rule);
- Linux x86_64 is the only platform, stated as such.

## 8. Initial issues

Filed on GitHub when the repository was created (M0 and 0.1.0 items; see the milestones there).
The seed's fifteen were revised: the architecture, pack format and wire-contract RFCs, the TOML
parser with span laws, pack admission with spanned pack diagnostics, the engine walk, renderers,
the helix pack and fixtures, the other four TOML packs, laws L1/L2/L4/L6/L8, `pack-author` skill.
Done in M0: workspace and gate, kernel in Lean and Rust, process files, Buildbot registration.
New: Aeneas extraction of the kernel, `suggest` kernel module, `cargo deny` and architecture
script, LSP/fuzz placeholders stay in later milestones.
