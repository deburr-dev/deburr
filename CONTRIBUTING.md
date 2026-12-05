# Contributing to deburr

**Suspected vulnerability?** Follow [SECURITY.md](SECURITY.md) to report it privately. Do not put security details in a public issue or PR.

## I want to...

| I want to... | Do this |
|---|---|
| Report a wrong diagnostic on a valid config | A [false positive](https://github.com/deburr-dev/deburr/issues/new?template=false_positive.yml) report. It is closed only with a fixture that reproduces it |
| Report broken behaviour | A [bug report](https://github.com/deburr-dev/deburr/issues/new?template=bug_report.yml) |
| Ask for a tool to be covered | A [pack request](https://github.com/deburr-dev/deburr/issues/new?template=pack_request.yml) |
| Fix or extend an existing pack | A PR that changes only `packs/<tool>/`, cites a source per table and adds fixtures (standing acceptance, [GOVERNANCE.md](GOVERNANCE.md)) |
| Propose a capability or change a contract | A [proposal](https://github.com/deburr-dev/deburr/issues/new?template=feature_request.yml); if it touches a contract it needs an [RFC](docs/rfcs/README.md) |

## Before writing code

1. Search the [issues](https://github.com/deburr-dev/deburr/issues) and the [RFC index](docs/rfcs/README.md).
2. Describe a concrete outcome. The owner triages it under [GOVERNANCE.md](GOVERNANCE.md). Wait for `accepted` before substantial implementation. A typo, broken link or similar obvious correction may go directly to a PR.
3. If design is required, use the [RFC lifecycle and template](docs/rfcs/README.md), link the tracking issue both ways and add the index row. You can submit a draft for review; only the owner accepts it.

## Implement and qualify

Read [AGENTS.md](AGENTS.md). deburr targets Linux x86_64 only. Install the pinned Rust and Lean
toolchains, Python 3.11+, cargo-tauten 0.6.0 and `cargo install cargo-deny --version 0.21.0 --locked`.
Before qualification, use a **networked bootstrap** from the checkout:

```sh
cargo fetch --locked     # after each lockfile change, using the same CARGO_HOME as the gate
cargo deny fetch db      # refresh the RustSec advisory cache
```

Run the gate offline. Missing dependencies or a missing or stale advisory database (over seven
days) fail qualification; refresh the caches separately, never skip the check. Changes to direct
third parties or locked registry versions require reviewing their code and purpose (including
transitives) and updating the exact tables in `scripts/check_architecture.py`. No network clients
are admitted before 1.0; adding a crate to `Cargo.lock` is not approval.

```sh
scripts/gate            # dependency policy, fmt, clippy, tests, tauten, Lean, kernel mutants, docs
scripts/gate --fast     # the same without the mutant run
```

Decision logic goes in `deburr-kernel` **Lean first**: change `proofs/Deburr/*.lean`, prove it, regenerate the vectors (`scripts/proofs --write`), then change the Rust until `cargo test -p deburr-kernel` passes. The qualification authority for `main` is the local Buildbot (`.ci/pilot.json`, gates `test`, `proofs`, `tauten`, `package`); there are no GitHub Actions workflows. External contributors need not operate it; the owner qualifies the exact source.

## Check pack drift (weekly, maintainer only)

Run `scripts/packs_watch` for all bundled packs, or pass one or more manifest paths, e.g.
`scripts/packs_watch packs/atuin/pack.toml`. This separate Python 3.11+ scanner defaults to GETs
to `api.github.com`; `deburr check` stays offline. Scanning needs no checkout, writes no files and
doesn't run pack hooks, download programs or open issues or PRs. An optional `GITHUB_TOKEN` raises
GitHub's anonymous read rate limit.

Each JSON output line describes one pack. `baseline` resolves the **upper verified release**;
`sources` resolves each cited rev and its watched files. An older citation (e.g. tuicr's
`history` source) is checked at its own pin. `pin_to_baseline` explains differences already present
at the verified release; it is **not** a new-release alert. Every watched path, even one absent
at the baseline, participates in comparisons after that release.

The scan enumerates the repository's currently visible **tags**, not the latest GitHub Release.
Eligible names are format-1 numeric dotted versions with optional `v`/`V`; prereleases, moving
channel names and component-prefixed tags are not releases under this rule. Releases are ordered
numerically (including CalVer); ambiguous numeric aliases at or above the bound stop the scan.
Every adjacent pair is compared, so a reverted change appears twice. `changes` names exact watched
paths, their source IDs and their old/new mode, type and object ID (`null` = absent). A rename away
from a watched path is a removal there. Follow the commit comparison link and review the citations:
a changed file alone does not prove a changed config rule or justify a verified-range bump.

Exit **0** means `unchanged` for all inspected transitions or `no-new-release`; **1** means at
least one `changed` pack; **2** means incomplete evidence (`unknown` takes precedence). Missing
pins, malformed responses, truncated trees, HTTP errors and resource limits are not clean scans.
Each manifest has a 64-request / 64 MiB budget (16 MiB per response, 10-second socket timeout);
one recursive tree query covers all watched paths at a commit. Investigate the reported error
before relying on the result. Nothing schedules a scan.

For an offline investigation, `scripts/packs_watch --replay responses.json packs/atuin/pack.toml`
reads a JSON object mapping API request paths to their response bodies; an absent response fails
without network fallback. Include `/repos/OWNER/REPO/tags?per_page=100&page=1` and successive
pages through `[]`, `/repos/OWNER/REPO/git/commits/SHA` for each inspected commit, and
`/repos/OWNER/REPO/git/trees/TREE_SHA?recursive=1` for its root tree.
`python3 scripts/test_packs_watch.py` exercises this mode without GitHub access.

### Preview or explicitly apply a maintainer action

```sh
scripts/packs_watch --plan atuin         # GET only: includes the tracker/PR decision
scripts/packs_watch --notify atuin       # opt in to issue notification only
scripts/packs_watch --propose-range helix # opt in to a range-only PR, if eligible
```

Use a trusted copy of the command. These modes accept **one bundled pack ID**, never a manifest,
saved report or replay. They read the manifest from the current `main` of **deburr-dev/deburr**,
scan upstream and recheck their evidence before publication. Incomplete evidence exits 2; a
completed decision exits 0 (including deliberate no-action). Local checkouts, forks and their
remotes cannot select the destination. Writes need a maintainer's `gh` credentials for github.com
(issues/labels for notifications, contents and pull requests for proposals).

For source/docs or a mixed pack such as Starship, `--notify` links each changed path at each
transition, even a revert. It finds the exact `<!-- deburr-packs-watch:PACK -->` marker across
open **and closed** issues; an ambiguous or untrusted marker needs human review. Previously linked
diffs, including those already in [the original Atuin issue](https://github.com/deburr-dev/deburr/issues/85),
need no write. New evidence appends to the tracker in `Packs`; one closed as completed
can be reopened, but `declined` or `not_planned` decisions are respected. Human notes are
never replaced. Unchanged, unknown and no-new-release scans do not open issues.
Creation/commenting reserves a temporary, unique `deburr-watch-lock-<pack-id-hash>` repository **label**
so independent writers cannot race. A held label stops another writer. After an interrupted or
ambiguous write, first stop other writers, inspect the issue and comments on GitHub, then remove
only that reservation manually and rerun `--plan`. Never blindly delete a live lock.

`--propose-range` requires `git`, the pinned Rust toolchain and a primed Cargo cache. It clones
public deburr `main` into a temporary directory, builds deburr with `--frozen`, matches the base
fixtures, and captures candidate fixtures with the rebuilt binary. Only the pack revision, upper
bound and regenerated digest/revision provenance may differ. A fixture behaviour change, stale
citation or symlink evidence needs manual review. No pack table, source pin, oracle, upstream
program or caller worktree is touched. Publication creates `packs/PACK` only if absent; an exact
interrupted proposal can be resumed. An occupied branch is never overwritten, an open PR is
not duplicated, and a closed PR for the same evidence isn't resubmitted. Inspect a stale branch
manually. The command never merges or force-pushes. Run the full gate and applicable real-tool
oracle before merging; fixture replay alone is not an upstream oracle.

There is **no schema table proposal** without an accepted, implemented and qualified importer
([#27](https://github.com/deburr-dev/deburr/issues/27)). A changed schema-only pack reports
`blocked-importer-27`; mixed manually reviewed packs get a review issue, not invented tables.
Scheduling and sustained observations remain part of [#28](https://github.com/deburr-dev/deburr/issues/28).

## Send the PR

- Title `feat:`, `fix:`, `chore:` or `pack:`; branch `<feat|fix|chore|pack>/<slug>`. Fill in the [PR template](.github/PULL_REQUEST_TEMPLATE.md).
- Use `Refs #N` in partial commits; `Closes #N` only in the change that lands the agreed outcome on `main`. Do not close an implementation issue because its RFC was merged.
- Show what you exercised and what happened (before/after output from the real binary). Distinguish observed results from checks not run. Do not commit logs as evidence.
- Update affected documentation and the [changelog](CHANGELOG.md). For RFC work, update the RFC's `implementation` field and its index row.
- For a pack: every table has a `src`, fixtures are added, laws pass. Never guess a key.
