//! Verdict, severity layers, suppression. Lean: `Deburr.Verdict` (VRD-1 .. VRD-4, SEV-1 .. SEV-3).

use crate::span::Span;
use crate::version::Standing;
use alloc::vec::Vec;

/// Severity, ordered `Info < Warning < Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sev {
    /// Informational.
    Info,
    /// Does not fail a run at the default fail level.
    Warning,
    /// Fails a run at the default fail level.
    Error,
}

/// What a finding is about, as far as the version verdict is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A key no version of the tool knows.
    UnknownKey,
    /// A table no version of the tool knows.
    UnknownSection,
    /// A value of the wrong type.
    WrongType,
    /// A value outside the allowed set, range or format.
    BadValue,
    /// A key that needs a newer tool version.
    NeedsNewer,
    /// A key removed in this tool version.
    Removed,
    /// A deprecated key.
    Deprecated,
    /// A syntax error.
    Syntax,
    /// A repeated key.
    DuplicateKey,
}

impl Kind {
    /// Lean `Kind.weakenable`: truth depends on the pack covering the tool version in use.
    #[must_use]
    pub const fn weakenable(self) -> bool {
        match self {
            Self::UnknownKey | Self::UnknownSection | Self::WrongType | Self::BadValue => true,
            Self::NeedsNewer
            | Self::Removed
            | Self::Deprecated
            | Self::Syntax
            | Self::DuplicateKey => false,
        }
    }
}

const fn outside(standing: Standing) -> bool {
    match standing {
        Standing::Newer | Standing::Older => true,
        Standing::Verified | Standing::Assumed => false,
    }
}

/// Lean `verdict`. Law L3: the result is never above `base`; outside the verified range a
/// table-dependent finding is at most a warning.
#[must_use]
pub fn verdict(kind: Kind, standing: Standing, base: Sev) -> Sev {
    if kind.weakenable() && outside(standing) {
        base.min(Sev::Warning)
    } else {
        base
    }
}

/// Lean `judge`: nothing under a `free` node.
#[must_use]
pub fn judge(free: bool, kind: Kind, standing: Standing, base: Sev) -> Option<Sev> {
    if free {
        None
    } else {
        Some(verdict(kind, standing, base))
    }
}

/// A configured severity: off, or a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Suppressed.
    Off,
    /// Reported at this severity.
    At(Sev),
}

impl Level {
    const fn apply(self) -> Option<Sev> {
        match self {
            Self::Off => None,
            Self::At(sev) => Some(sev),
        }
    }
}

/// Lean `resolve`: final severity (`None` = suppressed). Precedence CLI > inline > project > pack
/// default. A syntax finding is never changed or suppressed.
#[must_use]
pub fn resolve(
    is_syntax: bool,
    pack: Sev,
    project: Option<Level>,
    inline: Option<Level>,
    cli: Option<Level>,
) -> Option<Sev> {
    if is_syntax {
        return Some(pack);
    }
    match (cli, inline, project) {
        (Some(level), _, _) | (None, Some(level), _) | (None, None, Some(level)) => level.apply(),
        (None, None, None) => Some(pack),
    }
}

/// An inline suppression: a finding code over a target span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Supp {
    /// Finding code it silences.
    pub code: u32,
    /// Where it applies.
    pub target: Span,
}

/// A finding as far as suppression is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// Finding code.
    pub code: u32,
    /// Primary span.
    pub span: Span,
}

impl Supp {
    /// Lean `Supp.covers`.
    #[must_use]
    pub const fn covers(&self, hit: &Hit) -> bool {
        self.code == hit.code && self.target.contains(hit.span)
    }
}

/// Lean `suppressed`.
#[must_use]
pub fn suppressed(sups: &[Supp], hit: &Hit) -> bool {
    let mut i: usize = 0;
    while let Some(s) = sups.get(i) {
        if s.covers(hit) {
            return true;
        }
        i = i.saturating_add(1);
    }
    false
}

/// Lean `unused`: indices of suppressions that cover no finding (each is reported, SEV-3).
#[must_use]
pub fn unused(sups: &[Supp], hits: &[Hit]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i: usize = 0;
    while let Some(s) = sups.get(i) {
        let mut used = false;
        let mut j: usize = 0;
        while let Some(h) = hits.get(j) {
            if s.covers(h) {
                used = true;
            }
            j = j.saturating_add(1);
        }
        if !used {
            out.push(i);
        }
        i = i.saturating_add(1);
    }
    out
}
