# 00 · Vision and scope

Design for a standalone linter for dotfiles and tool configuration files, named **deburr**
(decided; see [05-names.md](05-names.md)).

> **Status (2026-12-04):** moved into the repository from the seed design in
> `scratch/dotfiles-linter-design/` (which is left untouched) and **updated for the owner
> decisions below, which override anything else in these documents.** Milestone M0 has produced
> the kernel (Lean specification and proofs, Rust mirror); parsers, packs and the CLI are stubs.
> Where building something showed the design to be wrong, the text is fixed and the change is
> listed in [docs/spec/decisions.md](../spec/decisions.md).

## Owner decisions after the seed design (they override the text below)

| # | Decision | Effect on the design |
|---|---|---|
| D1 | Name `deburr`; organisation `github.com/deburr-dev`; repository `deburr-dev/deburr` | Q8 closed. No `.dev` domain: the site is GitHub Pages at `deburr-dev.github.io`, in its own repository |
| D2 | Scope: **user-level dotfiles only** | Q1 closed. Project-level tools (ruff, zola, git-cliff, mise project files) are out of scope, not "admitted at near-zero cost" |
| D3 | **Linux x86_64 only.** No macOS, no aarch64, no Windows | Q12 closed. Matches workspace policy `PLATFORM-LINUX-X64-2026-10-09`. One static musl binary |
| D4 | **No registry before 1.0.** Packs are embedded in the binary. Freshness comes from releases plus the upstream drift watcher (opens PRs and issues). Users may supply extra or overriding pack files locally, trusted by a pinned sha256 in config or by an explicit interactive approval that records the hash. No network access in `check`. A ports-level seam keeps a registry possible after 1.0 without touching core; none is built | Q3 closed. Signed snapshots, `packs update`, `index.json`, the 0.4.0 milestone and the signing key are removed from the plan ([01](01-definitions-freshness.md) §6) |
| D5 | **Lean first.** The kernel's claims (spans and positions, version order and range membership, the verdict and severity lattice including "outside the verified range can only lower severity, never raise it", suppression, exit status, pack admission and selection) are specified and proved in Lean 4 before the Rust kernel is written; the Rust mirrors the Lean definitions and is tied back by generated vectors and mutation-checked differential tests | Q11 closed, strengthened. See [docs/spec/kernel.md](../spec/kernel.md) |
| D6 | **Local-first build and release on Buildbot**, not GitHub Actions. GitHub is for source, issues, RFCs, release upload and Pages | Q6 closed in favour of local qualification. All `.github/workflows` of the seed plan are dropped; see [03](03-implementation-plan.md) §6 and `docs/RELEASING.md` |
| D7 | Adopt gripsack's GitHub process: issues, RFCs, milestones, grooming, labels, governance | Q7 closed: the owner alone accepts RFCs ([04](04-project-process.md)) |

Questions still open (owner): Q4 probing the installed tool by default, Q5 how many first-party
packs, Q9 local JSON Schema import, Q10 positioning versus schema-based tools. They are tracked as
`needs-owner` issues.

Reading order: this file, then [01](01-definitions-freshness.md) (how definitions stay fresh),
[02](02-architecture.md), [03](03-implementation-plan.md), [04](04-project-process.md), [05](05-names.md).

## 1. The problem

A tool's config file is an untyped program. `scrollof = 5` in Helix, `[colours]` in Alacritty,
`defaultBranch` under the wrong section in `.gitconfig`: nothing checks these when you write
them. What happens next depends on the tool, and each outcome is bad in its own way:

| What the tool does with a key it does not know | Example (to be confirmed per tool in M0) | What the user experiences |
|---|---|---|
| **Ignores it silently** | git, atuin | The setting never takes effect. Found weeks later, or never |
| **Warns somewhere you do not look** | alacritty (log), starship (stderr at prompt time) | A warning scrolls past once, in a different terminal |
| **Rejects the whole file** | helix (`deny_unknown_fields`), ssh | The tool starts with defaults or refuses to start, an hour after the edit, on another machine |

The second axis is **time**. Config keys are added, renamed and removed between tool versions.
A dotfiles repository is applied to several machines with different tool versions, so "valid" is
a function of (file, tool, tool version), not of the file alone.

No widely used tool answers "is this file valid for the version of the tool I have, and where
exactly is it wrong?" across the formats dotfiles actually use. Schema-driven editors (taplo,
tombi, yaml-language-server, the `lintel` crate) cover TOML/YAML/JSON when a JSON Schema exists,
are not version-aware, and do not cover `gitconfig`, `ssh_config` or KDL. (This is my reading of
the landscape as of December 2026; verify before it goes on a website.)

## 2. What the project is

One sentence: **a fast, offline, version-aware checker that reads a config file, knows which tool
and version it is for, and reports every problem with an exact source span, a stable code and a
fix.**

```console
$ deburr check ~/.config
error[DBR-K001]: unknown key `scrollof` in [editor]
 --> ~/.config/helix/config.toml:4:1
  |
4 | scrollof = 5
  | ^^^^^^^^ not a helix 25.07 key
  |
  = help: did you mean `scrolloff`?
  = note: helix 25.07 (probed: hx --version) · pack helix r14, verified 24.03–25.07

warning[DBR-D002]: `editor.inline-diagnostics` needs helix 25.01; this machine has 24.07
 --> ~/.config/helix/config.toml:9:1
```

Three surfaces over one engine:

1. **CLI** (`deburr check`, `explain`, `packs`, `lsp`): local use, pre-commit, CI.
2. **LSP server** (`deburr lsp`): diagnostics, hover, completion and quick fixes in the editor
   while the file is being written.
3. **Machine contract**: stable JSON (and SARIF) with byte spans, so another program (gripsack,
   a CI annotator, an agent) renders or acts on the findings.

## 3. Users

| User | What they want | Surface |
|---|---|---|
| Someone editing `~/.config/*` | The typo underlined now, with the right key suggested | LSP, CLI |
| A dotfiles-repo owner (gripsack, chezmoi, stow, yadm, bare git) | CI that fails on a broken config before it reaches a machine | CLI in CI, pre-commit |
| Someone upgrading a tool | "Which of my keys were renamed or removed in the new version?" | `deburr check --tool-version helix=25.07` |
| A coding agent editing config | A machine-readable verdict with a fix it can apply | JSON |
| gripsack | Span-accurate config diagnostics without carrying a linter in its core | Subprocess + JSON |
| A tool author | One place that holds their config surface per version | A pack, generated from their schema |

## 4. Non-goals

- **Not a dotfile manager.** It deploys nothing and writes nothing outside an explicit `--fix`.
- **Not a formatter.**
- **Not a linter for configuration written as code**: shell rc files, `init.lua`, Vimscript,
  Emacs Lisp, Nix. Those are programs; shellcheck, luacheck and friends exist.
- **Not a general JSON Schema validator.** JSON Schema is an import format for definitions
  ([01](01-definitions-freshness.md) §5), not the engine's model.
- **Not a secrets scanner.** It will not print secret values ([02](02-architecture.md), law L7),
  and that is all it promises on the subject.
- **Not a network client.** `check` cannot reach the network by construction, and before 1.0 no
  other command does either (D4).
- **Not a linter for project-level configuration** (D2) **and not for macOS or Windows** (D3).
- **No scripting or plugin runtime in 1.0.** Rules are data plus rules compiled into the binary.
- **Not tied to gripsack.** gripsack is one consumer.

Scope (decided, D2): the product is about **user-level tool configuration** (helix, alacritty,
atuin, starship, jj, git, ssh, ...). Project-level tools that the old packs covered (ruff, zola,
git-cliff, mise project files) are out of scope.

## 5. What we learned from griplint

Sources read: the deleted crate at `353d4500^:crates/griplint` (about 1,850 lines of Rust, 23 packs,
473 fixture files), its author skill (`.agents/skills/griplint-author/SKILL.md`), the watcher
(`scripts/check_upstream.py`, `.github/workflows/upstream-watch.yml`), RFCs
`2026-08-24-validation-plugins`, `2026-08-26-linters-in-core`, `2026-09-02-critique-response-0-17-14`,
`2026-11-09-front-door`, the `griplint-py` and `griplint-conformance` repositories, and the 48
closed `linter` issues.

### 5.1 What was good (keep)

| Practice | Evidence | Carried into |
|---|---|---|
| **Definitions are data, not code.** A new tool is a data PR | "first-party linters are ~95% data" (RFC linters-in-core, move 3) | Packs ([01](01-definitions-freshness.md) §4) |
| **Diagnostics point at the exact place, with a did-you-mean** | The feature users named | Byte spans on every node ([02](02-architecture.md) §4) |
| **Never guess a key.** Every entry traces to docs or source, cited per section | Author skill, §1; helix pack comments cite `helix-view/src/annotations/diagnostics.rs` at a tag | `src` on every pack table; reviewed in PRs |
| **Partial coverage beats wrong coverage.** Free-form sections are declared, not validated | `_free = true` for keymaps and user-named tables | `free` nodes; law L2 |
| **A linter that cries wolf gets turned off.** Never error on a file it does not handle, an unknown tool version, or a weird-but-legal config | The six conformance checks in `griplint-conformance` | Executable laws L1–L7 |
| **A fixed minimum fixture set per tool** (clean, typo-key, wrong-type, bad-choice, free-form, unknown-section, version-stale, ignored-file, parse-error) with golden output | 473 fixture files | Ported as the first test corpus |
| **Audit against a real dotfiles corpus** found real gaps (missing yazi theme sections, helix `editor.lsp`, a false W10) | commit `6b4dddff` (0.17.3) | Corpus ratchet ([03](03-implementation-plan.md) §4) |
| **One renderer, serialized diagnostics across process boundaries** | RFC validation-plugins §6 | JSON wire contract; consumers may render |
| **No PATH discovery of the linter itself** | RFC validation-plugins §7: "discovery is how configs end up silently unlinted on one machine and linted on another" | gripsack pins the binary as a tool ([02](02-architecture.md) §9) |

### 5.2 Why it bloated gripsack and was removed

1. **It was a second product inside a product.** RFC 0059 ("front door") lists griplint under
   "cut the second products". Commit `353d4500` records the end state: "no grip command or
   workspace setting used it". The external reviewer called the comparison-table row
   "config linters with spans" *a criterion invented to win*. As a feature it had no owner inside
   gripsack; as a product it has users gripsack does not.
2. **It dragged an ecosystem with it.** Within one week (24–27 August 2026) it had three
   architectures: Python packages provisioned by `uv` into a frontend venv (0.5.0), a
   core-driven NDJSON plugin host
   with lifecycle, receipts and lockfile pins (0.13–0.14), then an in-crate engine (0.15). Each
   one added surface to gripsack: a `[linters]` table, `lint=` in the IR, a PyPI-style index on
   the website, a conformance repository, release-order rules for two extra crates.
3. **Pack cadence was welded to core cadence.** A pack fix shipped only in a lockstep gripsack
   release with gripsack's full qualification (the corpus-audit pack fixes rode in 0.17.3 beside
   unrelated fetch and store changes). Definitions change weekly; a proved transaction engine
   should not.
4. **The freshness watch produced work, not answers.** It compared the latest upstream tag with a
   version *prefix* (`supported = ["25."]`) and opened an issue. It did not say whether the config
   surface had changed. Fast-releasing tools flooded the tracker (zed, claude-code: a ticket per
   release until issue "Upstream watch creates a new maintenance ticket per release…" fixed it to
   one per pack). The 48 `linter` issues, all closed now, are dominated by "tables lag upstream
   TAG" tickets.
5. **Versions were a blunt instrument.** One table per tool, one version series. A user on an
   older tool was linted against newer keys; `W10` fired on current versions because lockfiles
   pinned `v25.7` and packs said `25.` (fixed in 0.17.3). Nothing could say "this key arrived in
   25.01".
6. **Spans were approximations.** The values came from `toml_edit`, the positions from a separate
   line scanner ported from Python (`document.rs`: "TOML by line walk, JSON by a token scanner,
   YAML by indentation"). Spans were a line and a column with no end; array members were "not
   addressable"; the fallback for a miss was line 1. Compatibility shims with the Python reference
   (`py_eq`, `pyrepr`) stayed in the Rust engine.
7. **The rule vocabulary was too small.** Types, closed choices, one deprecation string. No value
   under a user-named table (`[language-server.NAME]`), no array item types, no unions with
   choices (helix `whitespace.render` had to drop its choices), no cross-key rules.
8. **Formats stopped at TOML/YAML/JSON.** KDL, RON, INI and line-directive formats were declared
   "external plugins forever", which excluded git and ssh, the two config files almost every
   developer has.
9. **The engine could not be reused.** It depended on `gripsack-ir` for `Diagnostic` and `Span`.

### 5.3 The conclusions that shape this design

- The linter is its own project with its own release train, and **packs release separately from
  the engine** (lesson 3).
- **Version is a first-class input**: per-key `since`/`removed`/`deprecated`, and a verdict that
  weakens honestly when the installed version is outside what a pack was verified against
  (lessons 5, 4).
- **Freshness is automated where upstream is machine-readable and silent where nothing changed**
  (lesson 4). See [01](01-definitions-freshness.md).
- **Spans come from the parser**, as byte ranges with both ends, for every node including array
  members (lesson 6).
- **gripsack integrates through a process boundary and a versioned JSON document**; its core
  learns no linter vocabulary (lessons 1, 2, 9).
- **The laws that keep a linter trusted are executable and run against every pack** (5.1).

## 6. What success looks like at 1.0

- `deburr check ~/.config` on a typical developer machine finishes in well under a second,
  offline, and every finding is correct for the installed tool versions.
- A false positive is treated as a bug with a fixture, and the corpus ratchet shows the rate.
- Each supported tool states, on a page (GitHub Pages, generated from the pack data), which versions it
  was verified against and how (derived from a schema, checked against the real binary, or
  reviewed by a person).
- gripsack users get span-accurate config diagnostics by declaring one pinned tool, and gripsack's
  dependency list does not grow.
- The contracts are frozen and versioned: CLI and exit statuses, `diagnostics/v1`, pack format 1.

## 7. Questions and their state

Q1-Q12 of the seed design. Decided ones point at the decision above.

| # | Question | State |
|---|---|---|
| Q1 | Scope | **Decided (D2):** user-level only |
| Q2 | Packs in the engine's repository or their own? | One repository (recommendation kept); with no registry there is one tag series, `vX.Y.Z` |
| Q3 | Signing / registry | **Decided (D4):** no registry before 1.0; local packs by pinned hash or recorded approval |
| Q4 | Is probing the installed tool (`hx --version`) on by default? | **Open** (`needs-owner`). Recommendation unchanged: on for interactive use, off under `CI=true` and with `--no-probe`; always reported |
| Q5 | How many packs are first-party; what happens to a stalled one? | **Open**. Recommendation unchanged ([01](01-definitions-freshness.md) §8) |
| Q6 | Hosted CI or local Buildbot? | **Decided (D6):** local Buildbot qualification; GitHub for source, releases, Pages |
| Q7 | RFC acceptance | **Decided (D7):** owner-only for everything except standing pack-data acceptance ([04](04-project-process.md) §7) |
| Q8 | Name, organisation, domain | **Decided (D1):** `deburr`, `deburr-dev`, `deburr-dev.github.io` |
| Q9 | Lint against a local JSON Schema for an unknown tool? | **Open**, low priority; local files only if ever |
| Q10 | Positioning beside taplo, tombi, yaml-language-server, `lintel` | **Open**; verify the landscape before publishing any claim |
| Q11 | How much is worth proving? | **Decided (D5):** the whole kernel, Lean first |
| Q12 | Platforms | **Decided (D3):** Linux x86_64 only |

## 8. Biggest risks

1. **The long tail again.** Packs are the product and the cost. The watcher, importer and evidence
   tiers reduce the cost; they do not remove it. If first-party packs are not held to "derived or
   oracle", this project repeats §5.2 item 4 with a nicer UI.
2. **False positives.** One wrong error on a valid config and the user removes the tool. Laws,
   the corpus ratchet and the version-standing weakening exist for this, and need to be in place
   before the pack count grows.
3. **Process weight versus a data project.** Tauten tiers, proofs and RFCs suit the engine. Applied
   to every pack edit they would stop contributions. The standing acceptance for pack data and
   the small kernel are the two valves.
4. **Local pack files are a trust boundary.** A user-supplied pack is data that decides what the
   linter reports and which binary names it may probe. Admission is a proved kernel decision
   (`ADM-*`): pinned hash or recorded approval, otherwise refused. A registry is a post-1.0
   possibility only (D4).
5. **Parser spans outside TOML are unverified** (YAML markers, KDL) until M0.
6. **Overlap with schema-based tools** for the files they already cover well; the differentiators
   (version awareness, git/ssh, closed-world packs) must be real by 0.3.
