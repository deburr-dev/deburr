# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog. deburr is
pre-1.0 and Linux x86_64 only.

## [Unreleased]

### Added
- The decision kernel `deburr-kernel` (positions and spans, version order and standing, verdict and
  severity layers, suppression, exit status, finding order, pack admission and selection), specified
  and proved in Lean 4 (`proofs/`) and mirrored in Rust, with differential tests against vectors
  generated from the Lean definitions. No user-visible command yet: `deburr --version` only.
