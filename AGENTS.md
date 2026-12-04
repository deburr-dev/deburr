# AGENTS.md: working agreements for deburr

deburr is a fast, offline, version-aware linter for **user-level dotfiles**: it reads a config file,
knows which tool and which tool version it is for, and reports every problem with an exact source
span, a stable code and a fix. One Rust binary, three surfaces (CLI, LSP, JSON contract). The
workspace rules in `~/workspace/AGENTS.md` apply (every top-level folder is a git repo, snapshots
via `wip`, no loose folders). This file adds to them.

Authority, in order: the owner's instructions; this file; `docs/design/00-vision.md` (owner
decisions D1-D7 override the rest of `docs/design/`); the RFCs in `docs/rfcs/`; `docs/spec/`.

## Mission, scope and non-goals

- Scope: user-level tool configuration only. Linux x86_64 only (policy `PLATFORM-LINUX-X64-2026-10-09`): no macOS, aarch64 or Windows.
- Not a dotfile manager, formatter, secrets scanner, general JSON Schema validator, or linter of config-as-code (shell rc, `init.lua`, Nix).
- **`check` never touches the network and writes nothing. There is no registry before 1.0.** Packs are embedded; a local pack file is admitted only by a pinned sha256 or a recorded approval (`ADM-*`). Do not add a network client, signing, `packs update` or a registry.

## Build and test

```
scripts/gate              # fmt, clippy -D warnings, tests, cargo tauten check, Lean proofs + vectors, kernel mutants, rfc front matter, docs checks
scripts/gate --fast       # without the 24-mutant calibration
scripts/proofs            # Lean theorems, axiom audit, vector drift (needs elan; toolchain pinned in proofs/lean-toolchain)
scripts/proofs --write    # regenerate proofs/vectors/kernel.txt after editing Lean
python3 scripts/kernel_mutants.py
cargo tauten check        # must report 0 errors; tauten-baseline.json is empty and never grows
```

`AGENTS.tauten.md` is the generated tauten profile (do not edit; `cargo tauten init --refresh-profile`). Where it and this file disagree, this file wins. Do not add `#[allow]`; an exception is `#[expect(lint, reason = "...")]`, never in the kernel. Do not grow the baseline to pass a task.

## Hard rules

1. **Lean first for decisions.** A new or changed kernel decision (position, span, version, verdict, severity, suppression, exit, order, admission, selection) is first written and proved in `proofs/Deburr/`, vectors regenerated, and only then mirrored in `crates/deburr-kernel`. No `sorry`, no `native_decide`, no axioms (`proofs/Audit.lean` enforces it). Never weaken a theorem, vector or mutant to pass. Say what is proved and what is only tested; `proofs/README.md` and `docs/spec/kernel.md` are the statement of record.
2. **Never guess a key.** Every pack entry traces to docs or source, cited per table (`src`). Partial coverage beats wrong coverage; free-form sections are declared `free`.
3. **A false positive is a bug with a fixture.** Close a `false-positive` issue only with a fixture that reproduces it.
4. **A version outside a pack's verified range, or an unknown version, can only lower a severity and never fails a run by itself** (law L3, `VRD-3`). Do not special-case it.
5. Kernel code: `no_std`, no dependencies, no `unwrap`/indexing/unchecked arithmetic/closures/floats, owned data, `while` over `get`. Core code takes capabilities as parameters; only `deburr-host` and `deburr` (edge) touch the world.
6. rustls-only if a TLS dependency is ever needed; no `openssl`/`native-tls`; no network crate at all before 1.0.
7. Secrets: the value of a key a pack marks `secret` never appears in any output (law L7).
8. Survival rule for artifacts (gripsack): keep only machine-checked proofs, tests guarding user-visible behaviour, and counterexample finders that caught a real bug. No committed logs, receipts or checkers of checkers.
9. Docs, rule table and CHANGELOG are updated in the same change. Public website copy describes only exercised capabilities; planned material is labelled planned.

## Issues, milestones, RFCs

All remaining and future work is a GitHub issue in a milestone; a commit that does it names the issue (`Refs #N`, `Closes #N` on the finishing one). The owner alone accepts RFCs; an agent never accepts its own. Designs costly to reverse are RFCs in `docs/rfcs/` (process in its README) with proof obligations first. Close an issue only when the work is on `main` and gated; never to make a count. Process: `GOVERNANCE.md`, `CONTRIBUTING.md`, labels in `.github/labels.yml`.

## CI and release (local-first)

Qualification authority is the local Buildbot (`ci-infra`, project `deburr`, `.ci/pilot.json`, gates `test`, `proofs`, `tauten`, `package`), not GitHub Actions; there are no workflows. GitHub holds source, issues, RFCs, release uploads and Pages. Releases are unsigned with SHA-256 checksums before 1.0: `docs/RELEASING.md`. Never tag a commit that has not passed `scripts/gate`. Do not push tags or publish without the owner. Do not publish to crates.io.

## Where things are

| Path | Holds |
|---|---|
| `crates/deburr-kernel` | Decisions; mirrors `proofs/Deburr/*.lean` (tier `kernel`) |
| `crates/deburr-syntax`, `-model`, `-engine`, `-lsp`, `-cli` | Core tier: parsers, packs/diagnostics, ports and drivers, language server, commands (mostly stubs until 0.1.0) |
| `crates/deburr-host`, `crates/deburr` | Edge: adapters (fs, probe, local packs); `main` |
| `proofs/` | Lean project, `vectors/kernel.txt`, `Audit.lean` |
| `docs/design/` | The design (seed, updated); `docs/spec/` component specs and `decisions.md`; `docs/rfcs/` |
| `scripts/` | `gate`, `proofs`, `kernel_mutants.py`, `rfc_frontmatter.py`, `labels.sh`, `release`, `local_ci.py` |
