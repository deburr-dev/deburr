# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog. deburr is
pre-1.0 and Linux x86_64 only.

## [Unreleased]

### Added
- Check the primary `config.toml` for herdr 0.9.5 and tuios 0.10.1
  ([#71](https://github.com/deburr-dev/deburr/issues/71), [#72](https://github.com/deburr-dev/deburr/issues/72)).
  Command settings are inert data. The tuios definition does not follow includes or drop-ins
  or report unknown fields in its case-insensitive structures.
- Atuin revision 2 covers 18.25.1–18.26.0, including the new sync mode and resume
  settings. Existing positional forms remain accepted; the historical `sync` table is
  not treated as a newly introduced table ([#85](https://github.com/deburr-dev/deburr/issues/85)).
- `deburr check`, `deburr explain` and `deburr packs list` work from source on Linux x86_64.
  The checker reads live paths or a `home=DIR` mirror, reports byte-spanned human or
  diagnostics/v1 output, and accepts explicit tool versions or a request/v1 document.
  It never fetches packs or writes fixes ([#16](https://github.com/deburr-dev/deburr/issues/16),
  [#17](https://github.com/deburr-dev/deburr/issues/17)).
- Embedded TOML definitions cover Helix, Starship, atuin, tuicr and strop. `--version`
  and `packs list` identify the definitions by revision and digest
  ([#18](https://github.com/deburr-dev/deburr/issues/18), [#19](https://github.com/deburr-dev/deburr/issues/19),
  [#49](https://github.com/deburr-dev/deburr/issues/49)).
- Suggestions choose the closest known key within the caller's edit-distance limit, with a
  stable tie-break when two keys are equally close ([#15](https://github.com/deburr-dev/deburr/issues/15)).
- Local and Buildbot qualification now reject unreviewed dependencies, disallowed licenses and
  known vulnerable crates offline. [Prepare the advisory cache](CONTRIBUTING.md) before running
  the gate ([#21](https://github.com/deburr-dev/deburr/issues/21)).
- `deburr-syntax` parses TOML into a spanned tree: a byte span on every key and value, array
  members and inline-table entries included; `parse` never panics, recovers, and reports syntax
  errors as data with code `DBR-S001`. Span laws are tested on the owner's configs, a corpus of
  190 old fixtures and generated and mutated input ([#13](https://github.com/deburr-dev/deburr/issues/13)).
- The decision kernel `deburr-kernel` (positions and spans, version order and standing, verdict and
  severity layers, suppression, exit status, finding order, pack admission and selection), specified
  and proved in Lean 4 (`proofs/`) and mirrored in Rust, with differential tests against vectors
  generated from the Lean definitions.
