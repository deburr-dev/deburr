# deburr

**An offline linter for user dotfiles on Linux x86_64.** deburr checks TOML keys and
values against embedded definitions for Helix, Starship, atuin, tuicr and strop. Each
finding points at the original bytes and carries a stable code. A supplied tool
version lets deburr distinguish a typo from a setting that belongs to another release.

[Website](https://deburr-dev.github.io/) · [Roadmap](https://github.com/deburr-dev/deburr/milestones) · [Design](docs/design/00-vision.md) · [Contributing](CONTRIBUTING.md)

## Installation

The [curl installer](https://raw.githubusercontent.com/deburr-dev/deburr-dev.github.io/main/install.sh)
installs a checksum-verified Linux x86_64 release into `~/.local/bin` without sudo or shell
profile changes. **No binary release is published yet**; the installer deliberately refuses
a default installation until one is qualified. You can inspect its options now:

```sh
curl -fsSL https://raw.githubusercontent.com/deburr-dev/deburr-dev.github.io/main/install.sh | sh -s -- --help
```

If Gripsack manages your binaries, use a pinned release as described in the
[consumer check](docs/RELEASING.md#gripsack-10-consumer-check-once-010-is-published)
rather than replacing a managed link.

## Try it from source

From a checkout:

```sh
cargo build --locked --release -p deburr
target/release/deburr packs list
target/release/deburr check ~/.config/helix
target/release/deburr explain DBR-K001
```

For a dotfiles repository that mirrors a home directory, use `--layout home=DIR`
so matching uses the *installed* path rather than a basename:

```console
$ deburr check --layout home=home --tool-version helix=25.07.1 home
error[DBR-K001]: unknown key `scrollof` in [editor]
 --> home/.config/helix/config.toml:3:1
```

`--format json` writes [diagnostics/v1](schema/diagnostics-v1.json) to stdout;
`--request -` accepts [request/v1](schema/request-v1.json) on stdin. A completed
check exits 0 below the fail threshold or 1 at/above it. Exit 2 means the check
could not complete, **not** that the input was clean.

## What gets checked

Only files matching a pack are checked; unrelated files and declared free-form
settings are not treated as mistakes. `check` neither writes files nor accesses the
network. This slice takes explicit tool versions; it does not run programs to
discover their versions, fetch schemas or apply fixes. Use `packs list` to see
each verified version range, evidence level and compiled digest.

The [TOML parser](crates/deburr-syntax) returns byte spans and recoverable syntax
errors (`DBR-S001`, including duplicate keys). The [kernel](docs/spec/kernel.md)
has proofs about its Lean definitions; its Rust mirror is tested against generated
vectors. Parsing, pack accuracy and rendering are tested, not proved.

The [Gripsack plan adapter](docs/rfcs/2026-12-05-gripsack-workspaces.md) is a
proposal. `home=DIR` is not a substitute for a layered Gripsack workspace.

## Development

Prepare the pinned toolchains and dependency caches as described in
[CONTRIBUTING.md](CONTRIBUTING.md). Run `scripts/gate` offline for the project checks
or `scripts/gate --fast` to omit mutant calibration.
See the [proof guide](proofs/README.md) for the boundary between proofs and tests, the
[RFC index](docs/rfcs/README.md) for design decisions, and [CONTRIBUTING.md](CONTRIBUTING.md)
to pick up an issue. [MIT license](LICENSE).
