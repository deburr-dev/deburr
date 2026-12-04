# 01 · Keeping definitions fresh: build time, run time, or both

> **Updated 2026-12-04 for owner decision D4 ([00](00-vision.md)): no registry before 1.0.**
> The seed recommendation (option C below) assumed a signed registry. §1 and §6 are rewritten:
> packs are embedded; freshness comes from releases and the watcher (§8); a user may supply local
> pack files, trusted by a pinned sha256 or a recorded interactive approval. §2 keeps the original
> comparison, read "option C" as "embedded packs plus the watcher plus local overrides".

The open question: how does the linter know the config surface of each tool, for the version on
this machine, without going stale and without becoming a supply-chain or reproducibility problem?

## 1. Recommendation in one paragraph

**Embedded, version-aware, offline, with a reviewed pipeline from upstream to pack and a narrow,
hash-trusted local override.** Definitions ("packs") are data, versioned *per key* by tool version.
Every binary embeds the packs it was built with and works offline on day one. Freshness comes from
**releases** (a new `deburr` release carries new packs) and from the **upstream drift watcher**,
which runs in our CI, compares upstream config surfaces and opens reviewed pull requests or one
issue per pack. `check` has no network capability at all, and before 1.0 neither does any other
command. A user who needs a tool we do not cover, or a fix before the next release, can supply a
local pack file; it is admitted only if its sha256 is pinned in `deburr.toml` or the user approved
that exact hash interactively (the approval records it). The linter detects the installed tool
version and weakens its verdict honestly when that version is outside what the pack was verified
against.

So: **upstream changes become pack PRs → packs ship inside releases → the binary can additionally
load locally supplied packs under a hash gate → the verdict depends on the detected tool
version.** A registry is a possible post-1.0 addition behind a ports-level seam (§6); nothing in
core knows about one.

## 2. The three options, weighed

| Criterion | A. Build-time only: packs compiled in, CI watch opens issues (griplint) | B. Run-time fetch of upstream schemas | C. Embedded packs + watcher + hash-trusted local packs, version-aware (chosen, D4) |
|---|---|---|---|
| **Correct for the tool version installed here** | Poor. One table per tool; old tool or new tool, same answer | Poor. Upstream `main` schema describes an unreleased version; most schemas carry no version history | Good. Per-key `since`/`removed`; verdict depends on detected version and the pack's verified range |
| **Fresh without a rebuild** | No. A pack fix needs a linter release (and in gripsack, a core release) | Yes, for tools that publish a schema | Partly. A new release carries new packs (releases are cheap, local); a local pack file covers the gap before it |
| **Offline** | Yes | No, or a cache with unclear age | Yes. Embedded packs always present; local pack files are optional |
| **Reproducible** (same inputs, same findings) | Yes per binary version | No. Depends on what upstream served that minute | Yes. Output names the pack digests and sources; `--locked` refuses unpinned local packs |
| **Supply-chain trust** | Trust the linter release | Trust N upstream repos, SchemaStore (open to anyone's PR), DNS and TLS, at lint time, on a machine holding your dotfiles | Trust the linter release; upstream data enters through reviewed PRs with pinned revisions; local packs only by hash |
| **Coverage of tools with no schema** (helix, alacritty, atuin, git, ssh, …) | Hand-curated | None | Hand-curated, same as A, plus importers where a schema exists |
| **False negatives from the schema language** | n/a | High. JSON Schema is open-world by default; many published schemas allow unknown keys, which is the one check users want most | Importer closes tables explicitly and a reviewer marks the free-form ones |
| **Privacy** | Nothing leaves the machine | Reveals which tools you configure, to several hosts, on every run | Nothing leaves the machine |
| **Maintenance cost** | High and noisy: an issue per upstream release, each needing manual research | Low for us, but we own none of the quality | Medium: importers and watcher are code we maintain; noise is low because unchanged surfaces auto-advance |
| **Failure mode** | Silent staleness | Flaky CI, different findings on two machines, a poisoned schema disables checks | A stale pack says so in the verdict; an untrusted local pack is refused and the embedded one stays selected |

Option B fails the house rules outright: gripsack's position is "pinned inputs, reproducible
resolution" and `grip check` is "offline by construction" (`docs/spec/architecture.md`). A linter
that phones several hosts while reading `~/.ssh/config` is not something this owner ships.

Option A is what we had. Its two real defects were not "build time" as such: they were
*one version per tool* and *a watcher that reported releases instead of changes*. C fixes both and
keeps A's virtues.

## 3. Where definitions actually come from

"Fetch the schema" assumes there is one. For the first-party candidates the truth is mixed
(checked with `gh api` on 2026-12-04 unless marked):

| Source kind | Tools (examples) | Quality | How we use it |
|---|---|---|---|
| **Schema published in the tool's repo, per tag** | starship (`.github/config-schema.json`, 180 KB), jj (`cli/src/config-schema.json`), mise (`schema/mise.json`), ruff (`ruff.schema.json`), yazi (`yazi-rs/schemas`: `yazi.json`, `keymap.json`, `theme.json`) | Best: generated from the tool's own types | **Importer**: JSON Schema at tag T → pack tables. Diffing two tags yields `since`/`removed` mechanically |
| **SchemaStore** (`SchemaStore/schemastore`) | lazygit, lazydocker, git-cliff, rustfmt, taplo, … | Mixed. Community-maintained, usually tracks latest only, often open-world | Discovery index and second-choice import source, pinned by commit. Never fetched by the linter |
| **Self-description by the binary** | `git help --config` (every config variable name), `ssh -Q` (algorithm lists), default-config dump commands where a tool has one | Exact for the installed version, but usually names without types | Oracle job in CI; later, an optional local cross-check (§8) |
| **Annotated default config in the repo** | atuin (`crates/atuin-client/config.toml`), alacritty man page (`extra/man/alacritty.5.scd`) | Good, semi-structured | Curated by hand; the file is listed in the pack's `watch` set |
| **Source only** (serde structs) | helix (`helix-view/src/editor.rs`), bottom, broot, television | Exact but needs reading | Curated by hand or agent with source citations; files listed in `watch` |
| **Prose docs only** | long tail | Lowest | Curated; marked `reviewed`; smallest first-party priority |

Consequence: any design that only *consumes* schemas covers perhaps a third of the tools users
care about, and not the two most common dotfiles (git, ssh). Curation is unavoidable; the design
goal is to make it cheap, cited and honest about its strength.

## 4. The definition model: compatibility data, not one table per version

The old pack was a single table with `supported = ["25."]`. The replacement follows the model
browser-compat data uses: **one table for all versions, each key annotated with when it applies.**

Illustrative authoring form (exact syntax is RFC work, [03](03-implementation-plan.md) M0):

```toml
pack = 1                       # pack format version
id = "helix"
revision = 14                  # monotone; the registry refuses a lower one

[tool]
upstream   = "github:helix-editor/helix"
versioning = "calver"          # how to order versions: semver | calver | numeric
probe      = { bin = "hx", args = "--version" }     # closed set of argument forms (§7)
on-unknown = "rejects"         # what the tool itself does: rejects | warns | ignores

[coverage]
verified = ["24.03", "25.07"]  # the tables were checked against every release in this range
evidence = "oracle"            # derived | oracle | reviewed

[[source]]
kind  = "source"
watch = ["helix-view/src/editor.rs", "helix-term/src/config.rs", "book/src/editor.md"]

[[file]]
id = "config"
format = "toml"
match  = ["{config}/helix/config.toml", ".helix/config.toml"]

[file.config.keys."editor"]
scrolloff   = "int"
line-number = { enum = ["absolute", "relative"] }
rulers      = "[int]"
auto-pairs  = { any = ["bool", "table"] }

[file.config.keys."editor.inline-diagnostics"]          # src: helix-view/src/annotations/diagnostics.rs
cursor-line = { enum = ["disable", "hint", "info", "warning", "error"], since = "25.01" }

[file.config.keys."language-server.*"]                  # user-named tables are a pattern, not free
command = "string"
args    = "[string]"

[file.config.keys."keys"]
"*" = "free"                                            # keymaps: declared free, never validated
```

Per key: a type expression, and optionally `since`, `removed`, `deprecated = { since, use, note }`,
`doc`, `secret = true`, `src`. That is enough to say all of:

- "unknown key" (in no version),
- "not yet: `inline-diagnostics` arrived in 25.01 and you have 24.07",
- "removed in 25.07; use `X`",
- "deprecated since 25.01".

The authoring form compiles to a **canonical compiled pack** (resolved, sorted, one JSON
document) whose SHA-256 is its identity. The engine reads only compiled packs. The compiler,
`deburr pack build|check`, is the same code in CI and for a contributor.

## 5. JSON Schema is an import format

The engine's model is small, closed-world by declaration, and total (every node kind is handled
or refused at pack admission). JSON Schema is none of these, so it is converted, not interpreted:

- `deburr pack import --schema X.json --tag T` maps the subset we support (`type`, `enum`,
  `properties`, `additionalProperties`, `patternProperties`, `items`, `anyOf`/`oneOf` of simple
  alternatives, `$ref`, `deprecated`, `description`) and **reports every construct it dropped**,
  so a reviewer sees what the pack does not check.
- Import across consecutive tags produces the `since`/`removed` annotations.
- A user may lint against a local schema file for a tool we do not know
  (`deburr check --schema ./x.json file`), through the same importer. Local files only.
- A `$schema` URL inside a config file is **never fetched**. It may select an already-known pack.

## 6. Packs in the binary, local packs, and the seam for a registry

**One repository** holds engine, packs and fixtures, so a pack change runs the engine's tests and
an engine change runs every pack. There is **one tag series**, `vX.Y.Z`. A pack fix ships in the
next engine release; releases are cheap by design (local Buildbot qualification, manual upload;
`docs/RELEASING.md`).

**Embedded packs.** Compiled into the binary at build time; trusted by the build. Each pack has an
`id`, a monotone `revision`, a sha256 over its canonical bytes, and a verified version range.

**Local packs.** `deburr.toml` (or `--pack FILE` for one run) names extra or overriding pack files:

```toml
[[pack]]
file   = "packs/mytool.toml"
sha256 = "9f2c…"          # pinned: admitted iff the file hashes to this
```

Admission is one kernel function, `admit` (Lean `Deburr.Admit`, claims ADM-1..5):

1. A pack whose format number or `engine_min` this binary cannot satisfy is **refused**, whatever
   the trust.
2. If the digest equals a pin for that pack id: **admitted** (`AdmittedByPin`). Non-interactive,
   reproducible; this is what CI uses.
3. If a pin exists for that id and the digest differs: **refused**. A pin dominates approvals.
4. If there is no pin and the user once approved exactly this digest (recorded by the host in the
   user's state directory): **admitted** (`AdmittedByApproval`).
5. Otherwise the answer is `NeedsApproval`. An interactive terminal may show the pack's id,
   revision, digest and summary and ask; "yes" records the digest. A non-interactive run treats it
   as **refused** (exit 2, "pack not trusted") and never as "clean".

Selection among admitted packs for one tool is `select` (SEL-1..4): a local pack outranks the
embedded one, then higher revision, then higher digest; the result does not depend on the order in
which candidates were found. The chosen pack's id, revision, digest and source (`embedded` or
`local`) are printed in the human footer and carried in every JSON/SARIF document. A pack cannot
make the linter run anything: probes are limited to a pack-declared binary basename and a closed
set of argument forms (§7), the same as for embedded packs.

**Honest limits.** A hash proves "this is the file you pinned", not that the pack is correct. A
wrong local pack yields wrong findings, attributed to it in the output. Approval is per digest, so
editing a pack asks again.

**The seam.** The host edge reads pack bytes through a ports-level trait (`PackSource`: list
candidates, read bytes). Embedded and local-file sources implement it. A future registry client
would be a third implementation that produces candidates for the same `admit`; core, engine and
kernel would not change. No registry client, index format, signature verification, cache layout or
`packs update` command exists or is planned before 1.0.

**Reproducibility.** `deburr.toml` pins make local packs reproducible. `--locked` refuses any local
pack that is not pinned by hash. The embedded set is identified by the engine version, printed in
`deburr --version` with the embedded pack digests.

**Staleness without the network.** The binary knows each pack's verified range. When a detected
tool version is newer than the range it says so in the finding and, once per run, suggests
upgrading deburr or supplying a local pack. It never checks for updates on its own.

## 7. Version awareness on the machine

The tool version is resolved per tool, in this order, and the **source is recorded** in the
output:

1. **Given by the caller**: `--tool-version helix=25.07`, or the request document a host program
   sends (gripsack knows exact versions from `gripsack.lock`; this is the best source there is).
2. **Declared in `deburr.toml`** for a repository that targets known versions.
3. **Probed**: run the tool's version command. Only the pack-declared binary *basename*, looked
   up on `PATH`, with one of a closed set of argument forms (`--version`, `-V`, `version`, `-v`),
   no stdin, scrubbed environment, a 2-second timeout and a 4 KiB output cap. A pack cannot name
   an arbitrary command line. `--no-probe` disables it; CI should.
4. **Unknown.**

The verdict then depends on where the version stands relative to the pack (a kernel decision,
`verdict::standing`):

| Tool version is… | Unknown key | `since` later than version | `removed` at or before version |
|---|---|---|---|
| Inside the verified range | **error** | error ("needs ≥ S") | error ("removed in R") |
| Newer than the verified range | **warning**, marked `unverified-version` ("unknown to packs verified through 25.07") | n/a | error |
| Older than the verified range | warning, marked `unverified-version` | error | n/a |
| Unknown (checked as the newest verified version; one note per file says the version was assumed) | **error**, marked `assumed-version` | n/a | n/a |

Wrong type and bad enum value follow the same weakening. This is law L3: *a version the pack was
not verified against can lower a finding's severity, never raise it, and never causes a failure
by itself* (the old conformance rule `version_coverage_is_warning_never_failure`, made precise).

## 8. How packs stay fresh: the watcher, rebuilt

The old watcher asked "is there a newer tag?". The new one asks "**did the config surface
change?**" and answers with a pull request. Weekly, per pack, for each upstream release newer
than `coverage.verified`:

| Pack's source kind | Automated step | Outcome |
|---|---|---|
| `schema` (in-repo or SchemaStore) | Fetch the schema at the new tag; run the importer; diff the compiled pack | No difference → **bot PR that only extends `verified`** (auto-mergeable once the gate and oracle pass). Difference → **bot PR with the regenerated tables**, new keys carrying `since` |
| `source` / `docs` with a `watch` set | `git diff OLD_TAG..NEW_TAG -- <watch files>` upstream | Empty diff → bot PR extending `verified`. Non-empty → **one issue per pack** (reused, never one per release) containing the diff of exactly those files and the checklist from the author skill |
| any, with an oracle | Run the pack's fixtures against the new binary in a container | Disagreement → the issue or PR is labelled `oracle-disagrees` with the failing fixture |

Properties this buys, each one a response to a failure listed in [00](00-vision.md) §5.2:

- A release that did not touch config costs nothing and opens nothing a human must read.
- A release that did, arrives as a diff, not as a research assignment.
- Fast-releasing tools do not flood the tracker.
- A pack nobody refreshes does not rot silently: its `verified` range stops advancing, the status
  page shows it, and the verdict weakens for users on newer versions (§7).

**Evidence tiers** (shown on the status page and in `deburr packs list`), in house style, where a
result is shown with the badge its controls admit:

| Tier | Meaning | Check that grants it |
|---|---|---|
| `derived` | Tables generated from an upstream machine-readable schema at pinned tags | Importer is reproducible in CI: regenerate and compare byte for byte |
| `oracle` | Fixtures agree with the real tool binary across the verified range | Oracle job: the tool accepts every `clean` fixture and, where the tool is strict, rejects every `typo-key` fixture |
| `reviewed` | Hand-curated with a citation per table, reviewed by a person | PR review; nothing mechanical |

A pack's tier is its weakest table's. First-party priority goes to tools that can reach `derived`
or `oracle`.

**Optional later step: local cross-check.** For tools whose binary can enumerate its own keys
(`git help --config`), `deburr doctor` could compare the installed tool's list with the pack and
report the difference. It is the only mechanism that is exactly right for the installed version.
Deferred; noted because it is the natural end point of "correct for what is installed".

## 9. Costs and what would change the recommendation

Costs we take on: an importer for a JSON Schema subset (when it lands); the watcher and bot-PR
workflow; admission logic for local packs; oracle container images per tool.

What would change the choice:

- **If a registry is ever wanted** (after 1.0): it is another `PackSource` implementation in the
  host edge with its own trust rules (keys, rollback protection, expiry), producing candidates for
  the same `admit`. It would need its own RFC. Never a fetch of raw upstream schemas.
- **If most target tools came to publish versioned schemas**: more packs become `derived`; the
  design does not change.
