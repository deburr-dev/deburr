# deburr

**A fast, offline, version-aware checker for dotfiles.** It reads a config file, knows which tool
and which tool version it is for, and reports every problem with an exact source span, a stable
code and a fix.

```console
$ deburr check ~/.config                        # planned (0.1.0): not implemented yet
error[DBR-K001]: unknown key `scrollof` in [editor]
 --> ~/.config/helix/config.toml:4:1
```

> **Status: milestone M0.** What exists is the decision kernel: the rules for positions, version
> order, how severe a finding is for the tool version in use, suppression, exit status and trust of
> pack files, written and **proved in Lean 4 first** (`proofs/`), mirrored in Rust
> (`crates/deburr-kernel`) and tested against vectors generated from the Lean definitions. There is
> no parser, no pack and no `check` command yet; `deburr --version` is all the binary does. Nothing
> on this page is claimed beyond that. The design and plan: [docs/design](docs/design/00-vision.md).

## Decisions that shape it

- User-level dotfiles only. Linux x86_64 only.
- Offline: `check` has no network access, and there is **no registry** before 1.0. Packs (tool
  definitions) are embedded in the binary; a locally supplied pack is trusted only by a pinned
  sha256 or an interactive approval that records it.
- A tool version outside what a pack was verified against can only lower a finding's severity,
  never raise it and never fail a run by itself. That is a theorem (`VRD-3`), not a convention.
- Local-first build and release (Buildbot), unsigned releases with checksums before 1.0.

## What is proved, tested, and assumed

[docs/spec/kernel.md](docs/spec/kernel.md) lists every claim with its Lean theorem and Rust
function. In short: **proved** (Lean, axiom-audited, no `sorry`): the claims about the Lean
definitions. **Tested**: that the Rust implements those definitions (6862 vectors, 24 mutants
killed). **Not covered**: parsers, packs, rendering, the LSP (not written yet).

## Develop

```sh
scripts/gate            # fmt, clippy, tests, cargo tauten check, Lean proofs + vectors, kernel mutants
scripts/gate --fast
```

Needs the pinned Rust toolchain, `cargo-tauten` 0.6.0, `elan`/Lean (pinned in
`proofs/lean-toolchain`). See [CONTRIBUTING.md](CONTRIBUTING.md), [GOVERNANCE.md](GOVERNANCE.md),
[AGENTS.md](AGENTS.md), [docs/RELEASING.md](docs/RELEASING.md). Licence: MIT.
