//! Deterministic finding order. Lean: `Deburr.Order` (ORD-1, ORD-2).

use alloc::vec::Vec;

/// The sort key of a finding. Field order is the comparison order (derived `Ord`), message last.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// Index of the file in the run's source table.
    pub file: u32,
    /// Start byte of the primary span.
    pub start: u32,
    /// End byte of the primary span.
    pub end: u32,
    /// Numeric rule code.
    pub code: u32,
    /// Message bytes.
    pub message: Vec<u8>,
}

/// Lean `sortKeys`: the unique ordered permutation of `keys`. Insertion sort; the order is total
/// and antisymmetric, so any sort gives the same list.
#[must_use]
pub fn sort_keys(keys: Vec<Key>) -> Vec<Key> {
    let mut out: Vec<Key> = Vec::new();
    for key in keys {
        let mut at = out.len();
        while at > 0 {
            let before = at.saturating_sub(1);
            match out.get(before) {
                Some(prev) if *prev > key => at = before,
                Some(_) | None => break,
            }
        }
        out.insert(at, key);
    }
    out
}
