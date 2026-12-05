//! Thresholded Levenshtein distance and best candidate. Lean: `Deburr.Suggest` (SUG-1, SUG-2).

use alloc::vec::Vec;

/// Only cells within `limit` columns of the diagonal can lie on an admissible edit path.
#[derive(Default)]
struct Row {
    start: usize,
    cells: Vec<usize>,
}

impl Row {
    fn cost(&self, column: usize, outside: usize) -> usize {
        if let Some(offset) = column.checked_sub(self.start) {
            self.cells.get(offset).copied().unwrap_or(outside)
        } else {
            outside
        }
    }

    fn base(&mut self, end: usize) {
        self.start = 0;
        self.cells.clear();
        let mut j: usize = 0;
        while j <= end {
            self.cells.push(j);
            j = j.saturating_add(1);
        }
    }

    fn advance(&mut self, prev: &Self, i: usize, byte: u8, cols: &[u8], limit: usize) -> bool {
        self.cells.clear();
        self.start = i.saturating_sub(limit);
        let end = cols.len().min(i.saturating_add(limit));
        let outside = limit.saturating_add(1);
        let mut left = outside;
        let mut best = outside;
        let mut j = self.start;
        if j == 0 {
            self.cells.push(i);
            left = i;
            best = i;
            j = 1;
        }
        while j <= end {
            let before = j.saturating_sub(1);
            let diagonal = prev.cost(before, outside);
            left = if cols.get(before) == Some(&byte) {
                diagonal
            } else {
                left.min(prev.cost(j, outside))
                    .min(diagonal)
                    .saturating_add(1)
            };
            best = best.min(left);
            self.cells.push(left);
            j = j.saturating_add(1);
        }
        best <= limit
    }
}

#[derive(Default)]
struct Scratch {
    prev: Row,
    curr: Row,
}

impl Scratch {
    fn distance(&mut self, a: &str, b: &str, limit: usize) -> Option<usize> {
        if a.len().abs_diff(b.len()) > limit {
            return None;
        }
        if a == b {
            return Some(0);
        }
        if limit == 0 {
            return None;
        }
        let (rows, cols) = if a.len() >= b.len() {
            (a.as_bytes(), b.as_bytes())
        } else {
            (b.as_bytes(), a.as_bytes())
        };
        if cols.is_empty() {
            return Some(rows.len());
        }
        self.prev.base(cols.len().min(limit));
        let mut i: usize = 0;
        while let Some(byte) = rows.get(i) {
            i = i.saturating_add(1);
            if !self.curr.advance(&self.prev, i, *byte, cols, limit) {
                return None;
            }
            core::mem::swap(&mut self.prev, &mut self.curr);
        }
        let cost = self.prev.cost(cols.len(), limit.saturating_add(1));
        (cost <= limit).then_some(cost)
    }
}

/// Byte-wise Levenshtein distance with unit edit costs; `None` exactly when over `limit`.
#[must_use]
pub fn bounded_distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    Scratch::default().distance(a, b, limit)
}

/// Closest key within the inclusive limit, breaking ties by smallest UTF-8 byte sequence.
#[must_use]
pub fn suggest<'a>(key: &str, candidates: &[&'a str], limit: usize) -> Option<&'a str> {
    let mut scratch = Scratch::default();
    // One past the last index represents no winner (also for an empty slice).
    let mut best = candidates.len();
    let mut bound = limit;
    let mut i: usize = 0;
    while let Some(&candidate) = candidates.get(i) {
        if let Some(d) = scratch.distance(key, candidate, bound) {
            if d == 0 {
                return Some(candidate);
            }
            let improves = d < bound
                || match candidates.get(best) {
                    Some(&previous) => candidate < previous,
                    None => true,
                };
            if improves {
                best = i;
                bound = d;
            }
        }
        i = i.saturating_add(1);
    }
    candidates.get(best).copied()
}
