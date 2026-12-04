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

Read [AGENTS.md](AGENTS.md). deburr targets Linux x86_64 only. Run the whole gate before you push:

```sh
scripts/gate            # fmt, clippy -D warnings, tests, cargo tauten check, Lean proofs, vectors, kernel mutants, docs checks
scripts/gate --fast     # the same without the mutant run
```

Decision logic goes in `deburr-kernel` **Lean first**: change `proofs/Deburr/*.lean`, prove it, regenerate the vectors (`scripts/proofs --write`), then change the Rust until `cargo test -p deburr-kernel` passes. The qualification authority for `main` is the local Buildbot (`.ci/pilot.json`, gates `test`, `proofs`, `tauten`, `package`); there are no GitHub Actions workflows. External contributors need not operate it; the owner qualifies the exact source.

## Send the PR

- Title `feat:`, `fix:`, `chore:` or `pack:`; branch `<feat|fix|chore|pack>/<slug>`. Fill in the [PR template](.github/PULL_REQUEST_TEMPLATE.md).
- Use `Refs #N` in partial commits; `Closes #N` only in the change that lands the agreed outcome on `main`. Do not close an implementation issue because its RFC was merged.
- Show what you exercised and what happened (before/after output from the real binary). Distinguish observed results from checks not run. Do not commit logs as evidence.
- Update affected documentation and the [changelog](CHANGELOG.md). For RFC work, update the RFC's `implementation` field and its index row.
- For a pack: every table has a `src`, fixtures are added, laws pass. Never guess a key.
