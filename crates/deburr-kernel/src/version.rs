//! Tool versions, ranges, standing. Lean: `Deburr.Version` (VER-1 .. VER-5).

use alloc::vec::Vec;

/// A non-empty list of numeric components. `25.7` and `25.7.0` are equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version(Vec<u64>);

/// Where a tool version stands against a pack's verified range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Inside the verified range.
    Verified,
    /// Above the verified range.
    Newer,
    /// Below the verified range.
    Older,
    /// Unknown: checked as the newest verified version.
    Assumed,
}

impl Version {
    /// Lean `parse`. One leading `v` or `V` is dropped; the rest is dot-separated decimal
    /// components, each below 2^64. Anything else is not a version (`None`).
    #[must_use]
    pub fn parse(text: &[u8]) -> Option<Self> {
        let body = match text.split_first() {
            Some((b'v' | b'V', rest)) => rest,
            Some(_) | None => text,
        };
        let mut parts = Vec::new();
        let mut current: Option<u64> = None;
        let mut i: usize = 0;
        loop {
            match body.get(i) {
                Some(b'.') => {
                    parts.push(current.take()?);
                }
                Some(digit @ b'0'..=b'9') => {
                    let d = u64::from(digit.saturating_sub(b'0'));
                    let value = current.unwrap_or(0).checked_mul(10)?.checked_add(d)?;
                    current = Some(value);
                }
                Some(_) => return None,
                None => {
                    parts.push(current.take()?);
                    return Some(Self(parts));
                }
            }
            i = i.saturating_add(1);
        }
    }

    /// Components, most significant first.
    #[must_use]
    pub fn components(&self) -> &[u64] {
        &self.0
    }

    /// Lean `vle`: `self <= other`, missing trailing components being zero.
    #[must_use]
    pub fn le(&self, other: &Self) -> bool {
        let n = self.0.len().max(other.0.len());
        let mut i: usize = 0;
        while i < n {
            let x = self.0.get(i).copied().unwrap_or(0);
            let y = other.0.get(i).copied().unwrap_or(0);
            if x < y {
                return true;
            }
            if x > y {
                return false;
            }
            i = i.saturating_add(1);
        }
        true
    }

    /// Lean `veq`.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.le(other) && other.le(self)
    }

    /// Lean `inRange`.
    #[must_use]
    pub fn in_range(&self, lo: &Self, hi: &Self) -> bool {
        lo.le(self) && self.le(hi)
    }

    /// Lean `sinceUnmet`: a key introduced in `since` is not available in `self`.
    #[must_use]
    pub fn since_unmet(&self, since: &Self) -> bool {
        !since.le(self)
    }

    /// Lean `removedBy`: a key removed in `removed` is gone in `self`.
    #[must_use]
    pub fn removed_by(&self, removed: &Self) -> bool {
        removed.le(self)
    }
}

/// Lean `standing`.
#[must_use]
pub fn standing(version: Option<&Version>, lo: &Version, hi: &Version) -> Standing {
    match version {
        None => Standing::Assumed,
        Some(v) => {
            if v.in_range(lo, hi) {
                Standing::Verified
            } else if v.le(hi) {
                Standing::Older
            } else {
                Standing::Newer
            }
        }
    }
}
