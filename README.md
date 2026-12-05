# deburr

**An offline linter for the dotfiles you use on more than one machine.**
If you type `scrollof` instead of `scrolloff` in your Helix config, that's a typo. If a setting works on
your laptop but not on a server running an older Helix, it may be a version mismatch.
deburr is being built to tell you which, point to the key in your file, and suggest a
fix when one is known.

[Website](https://deburr-dev.github.io/) · [Roadmap](https://github.com/deburr-dev/deburr/milestones) · [Design](docs/design/00-vision.md) · [Contributing](CONTRIBUTING.md)

## What works today

**Pre-release, Linux x86_64.** There is no `deburr check` command or tool definition pack
yet. Two parts are usable from the source tree:

- [The TOML parser](crates/deburr-syntax) returns a tree with byte ranges for keys and
  values, including entries inside inline tables. Invalid TOML returns syntax errors
  (`DBR-S001`) alongside a possibly partial tree; an editor needn't wait for a valid file.
- [The decision kernel](docs/spec/kernel.md) defines positions, version comparisons,
  severity, suppression, finding order, exit status and pack trust. The theorems are
  about the **Lean definitions**. The Rust mirror is **tested** against Lean-generated
  vectors; the TOML parser is tested separately, not proved.

To exercise the parser or run the current CLI from a checkout:

```sh
cargo test -p deburr-syntax
cargo run -p deburr -- --version
```

## What `check` is designed to do

Read user-level tool configuration, not shell scripts or editor plugins. Match a file to
an embedded tool definition (a *pack*), then check its keys against what that tool and
version understand. A file that matches no pack should produce no finding.

`check` is designed to write nothing and make no network requests. An unknown tool
version, or one outside a pack's verified range, must not fail a run by itself.
The [0.1.0 milestone](https://github.com/deburr-dev/deburr/milestone/2) tracks the first
end-to-end TOML checks; version probing and editor integration come later.

## Development

Prepare the pinned toolchains and dependency caches as described in
[CONTRIBUTING.md](CONTRIBUTING.md). Run `scripts/gate` offline for the project checks
or `scripts/gate --fast` to omit mutant calibration.
See the [proof guide](proofs/README.md) for the boundary between proofs and tests, the
[RFC index](docs/rfcs/README.md) for design decisions, and [CONTRIBUTING.md](CONTRIBUTING.md)
to pick up an issue. [MIT license](LICENSE).
