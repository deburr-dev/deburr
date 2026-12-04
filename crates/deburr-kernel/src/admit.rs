//! Pack admission and selection. Lean: `Deburr.Admit` (ADM-1 .. ADM-5, SEL-1 .. SEL-4).
//!
//! There is no registry before 1.0. Packs embedded in the binary are trusted by the build; a local
//! pack file is admitted only if its digest is pinned in config, or the user approved exactly that
//! digest (the host records the approval). A pin dominates: a digest that differs from a pin is
//! refused even if it was once approved. Format and engine compatibility cannot be overridden.

use alloc::vec::Vec;

/// A SHA-256 digest. Compared as a big-endian integer (derived byte order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Digest(pub [u8; 32]);

/// An opaque pack identifier (the pack's `id`), compared for equality only.
pub type PackId = Vec<u8>;

/// A pack offered for admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Pack id.
    pub id: PackId,
    /// Digest of the pack bytes.
    pub digest: Digest,
    /// The pack format number is one this engine reads.
    pub format_ok: bool,
    /// The engine satisfies the pack's `engine_min` and rule names.
    pub engine_ok: bool,
}

/// What the user has pinned in config and approved interactively.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trust {
    /// `(pack id, digest)` pins from config.
    pub pins: Vec<(PackId, Digest)>,
    /// `(pack id, digest)` approvals the host recorded.
    pub approvals: Vec<(PackId, Digest)>,
}

/// The outcome of `admit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Digest equals the pin for this id.
    AdmittedByPin,
    /// Digest was approved for this id and no pin exists.
    AdmittedByApproval,
    /// Pack format not readable by this engine.
    RefusedFormat,
    /// Engine too old for this pack.
    RefusedEngine,
    /// A pin exists for this id and the digest differs.
    RefusedPinMismatch,
    /// No pin and no approval: the host may ask the user.
    NeedsApproval,
}

impl Verdict {
    /// Lean `Verdict.admitted`.
    #[must_use]
    pub const fn admitted(self) -> bool {
        match self {
            Self::AdmittedByPin | Self::AdmittedByApproval => true,
            Self::RefusedFormat
            | Self::RefusedEngine
            | Self::RefusedPinMismatch
            | Self::NeedsApproval => false,
        }
    }
}

fn has_pin(trust: &Trust, id: &[u8]) -> bool {
    let mut i: usize = 0;
    while let Some((pin_id, _)) = trust.pins.get(i) {
        if pin_id.as_slice() == id {
            return true;
        }
        i = i.saturating_add(1);
    }
    false
}

fn listed(list: &[(PackId, Digest)], id: &[u8], digest: &Digest) -> bool {
    let mut i: usize = 0;
    while let Some((item_id, item_digest)) = list.get(i) {
        if item_id.as_slice() == id && item_digest == digest {
            return true;
        }
        i = i.saturating_add(1);
    }
    false
}

/// Lean `admit`.
#[must_use]
pub fn admit(trust: &Trust, candidate: &Candidate) -> Verdict {
    if !candidate.format_ok {
        Verdict::RefusedFormat
    } else if !candidate.engine_ok {
        Verdict::RefusedEngine
    } else if listed(&trust.pins, &candidate.id, &candidate.digest) {
        Verdict::AdmittedByPin
    } else if has_pin(trust, &candidate.id) {
        Verdict::RefusedPinMismatch
    } else if listed(&trust.approvals, &candidate.id, &candidate.digest) {
        Verdict::AdmittedByApproval
    } else {
        Verdict::NeedsApproval
    }
}

/// An admitted pack for one tool. Field order is the ranking order (derived `Ord`): a
/// user-supplied pack outranks the embedded one, then higher revision, then higher digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Admitted {
    /// User-supplied (not embedded).
    pub is_local: bool,
    /// Pack revision.
    pub revision: u32,
    /// Pack digest.
    pub digest: Digest,
}

/// Lean `select`: the best admitted pack, independent of candidate order (SEL-1 .. SEL-4).
#[must_use]
pub fn select(candidates: &[Admitted]) -> Option<Admitted> {
    let mut best: Option<Admitted> = None;
    let mut i: usize = 0;
    while let Some(c) = candidates.get(i) {
        best = match best {
            Some(b) if b >= *c => Some(b),
            Some(_) | None => Some(*c),
        };
        i = i.saturating_add(1);
    }
    best
}
