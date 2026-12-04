//! Exit status. Lean: `Deburr.Exit` (EXIT-1 .. EXIT-4).

use crate::verdict::Sev;

/// Lean `exit`: 2 if the run could not complete; else 1 if any finding is at or above `fail_on`;
/// else 0.
#[must_use]
pub fn exit_status(fail_on: Sev, findings: &[Sev], could_not_run: bool) -> u8 {
    if could_not_run {
        return 2;
    }
    let mut i: usize = 0;
    while let Some(sev) = findings.get(i) {
        if *sev >= fail_on {
            return 1;
        }
        i = i.saturating_add(1);
    }
    0
}
