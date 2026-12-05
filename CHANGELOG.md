# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog. deburr is
pre-1.0 and Linux x86_64 only.

## [Unreleased]

### Added
- `deburr-syntax` parses TOML into a spanned tree: a byte span on every key and value, array
  members and inline-table entries included; `parse` never panics, recovers, and reports syntax
  errors as data with code `DBR-S001`. Span laws are tested on the owner's configs, a corpus of
  190 old fixtures and generated and mutated input ([#13](https://github.com/deburr-dev/deburr/issues/13)).
- The decision kernel `deburr-kernel` (positions and spans, version order and standing, verdict and
  severity layers, suppression, exit status, finding order, pack admission and selection), specified
  and proved in Lean 4 (`proofs/`) and mirrored in Rust, with differential tests against vectors
  generated from the Lean definitions. No user-visible command yet: `deburr --version` only.
