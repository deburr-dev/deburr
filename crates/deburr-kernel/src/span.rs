//! Spans. Lean: `Deburr.Span` (SPAN-1 .. SPAN-3).

/// A half-open byte range. Constructed only with `start <= end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    start: u32,
    end: u32,
}

impl Span {
    /// `None` unless `start <= end`.
    #[must_use]
    pub const fn new(start: u32, end: u32) -> Option<Self> {
        if start <= end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    /// First byte.
    #[must_use]
    pub const fn start(self) -> u32 {
        self.start
    }

    /// One past the last byte.
    #[must_use]
    pub const fn end(self) -> u32 {
        self.end
    }

    /// Lean `contains`: `self` contains `inner`.
    #[must_use]
    pub const fn contains(self, inner: Self) -> bool {
        self.start <= inner.start && inner.end <= self.end
    }

    /// Lean `hull`: the smallest span containing both.
    #[must_use]
    pub const fn hull(self, other: Self) -> Self {
        let start = if self.start <= other.start {
            self.start
        } else {
            other.start
        };
        let end = if self.end >= other.end {
            self.end
        } else {
            other.end
        };
        Self { start, end }
    }

    /// Lean `disjoint`: touching spans are disjoint.
    #[must_use]
    pub const fn disjoint(self, other: Self) -> bool {
        self.end <= other.start || other.end <= self.start
    }
}
