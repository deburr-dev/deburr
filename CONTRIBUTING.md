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
`scripts/packs_watch packs/atuin/pack.toml`. This separate Python 3.11+ command makes only GETs to
`api.github.com`; `deburr check` stays offline. No checkout, pack hook, downloaded program, importer,
issue, PR or file write is involved. An optional `GITHUB_TOKEN` raises GitHub's anonymous rate limit.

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
before relying on the result. Nothing schedules a scan, notifies upstream or proposes a refresh.

For an offline investigation, `scripts/packs_watch --replay responses.json packs/atuin/pack.toml`
reads a JSON object mapping API request paths to their response bodies; an absent response fails
without network fallback. Include `/repos/OWNER/REPO/tags?per_page=100&page=1` and successive
pages through `[]`, `/repos/OWNER/REPO/git/commits/SHA` for each inspected commit, and
`/repos/OWNER/REPO/git/trees/TREE_SHA?recursive=1` for its root tree.
`python3 scripts/test_packs_watch.py` exercises this mode without GitHub access.

## Send the PR

- Title `feat:`, `fix:`, `chore:` or `pack:`; branch `<feat|fix|chore|pack>/<slug>`. Fill in the [PR template](.github/PULL_REQUEST_TEMPLATE.md).
- Use `Refs #N` in partial commits; `Closes #N` only in the change that lands the agreed outcome on `main`. Do not close an implementation issue because its RFC was merged.
- Show what you exercised and what happened (before/after output from the real binary). Distinguish observed results from checks not run. Do not commit logs as evidence.
- Update affected documentation and the [changelog](CHANGELOG.md). For RFC work, update the RFC's `implementation` field and its index row.
- For a pack: every table has a `src`, fixtures are added, laws pass. Never guess a key.
