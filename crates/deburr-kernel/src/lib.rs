//! Decisions, as total functions over plain data. No IO, no panics, no dependencies.
//!
//! Every module mirrors a Lean module in `proofs/Deburr/` (the specification, with its theorems
//! proved there first). `proofs/vectors/kernel.txt` is generated from the Lean definitions and
//! replayed against this crate by `tests/lean_vectors.rs`, which is the tie between the two.
//! Claim IDs (`POS-1`, `VRD-3`, ...) are the theorem groups named in the Lean files and in
//! `docs/design/02-architecture.md` §3.
#![no_std]
extern crate alloc;

pub mod admit;
pub mod exit;
pub mod order;
pub mod position;
pub mod span;
pub mod suggest;
pub mod verdict;
pub mod version;
