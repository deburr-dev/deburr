use std::{collections::BTreeMap, ptr};

use deburr_kernel::verdict::Sev;
use deburr_model::{File, Pack, report::Report};

use crate::{Input, PackSource, discover, report};

/// One validated deployment row. Only a desired regular/executable has a workspace
/// source here. Excluded rows carry a reason instead, never a path to open.
#[derive(Debug)]
pub enum PlanRow {
    File { destination: String, source: String },
    Skip(LayoutSkip),
}

impl PlanRow {
    /// The consumer matches this logical destination; it never opens it as a path.
    #[tauten::effects()]
    pub fn destination(&self) -> &str {
        match self {
            Self::File { destination, .. } => destination,
            Self::Skip(skip) => &skip.destination,
        }
    }
}

/// Read-only access pinned to the explicitly selected workspace.
pub trait WorkspaceRead {
    /// Return the source spelling for diagnostics, without resolving it into a store or home.
    /// # Errors
    /// The display path cannot be represented losslessly.
    fn display(&self, source: &str) -> Result<String, String>;
    /// Read a regular file beneath the pinned root, without traversing links or protected state.
    /// # Errors
    /// An unsafe, unavailable, changed or oversized source makes the check incomplete.
    fn read_source(&self, source: &str) -> Result<Vec<u8>, String>;
}

/// Exclusion from the layout, distinct from an unmatched workspace file.
#[derive(Debug)]
pub struct LayoutSkip {
    /// Plan destination whose source was not considered.
    pub destination: String,
    /// Why this row cannot be checked as a complete workspace file.
    pub reason: &'static str,
}

/// Completed workspace report with deployment exclusions kept separate from findings.
#[derive(Debug)]
pub struct PlanReport {
    /// The ordinary diagnostic frame, with source paths and no fixes.
    pub report: Report,
    /// Exclusions in bytewise destination order.
    pub layout_skips: Vec<LayoutSkip>,
    /// The ordinary failure-threshold status for these findings.
    pub status: u8,
}

/// Match destinations in the target home; check only the workspace sources they select.
/// No discovery, tools, version probes, or edits are authorized by a plan.
///
/// # Errors
/// Conflicting projections or unreadable selected sources refuse the entire report.
#[tauten::effects(fs_read, fail)]
pub fn check_plan(
    fs: &impl WorkspaceRead,
    packs: &impl PackSource,
    rows: Vec<PlanRow>,
    versions: &BTreeMap<String, String>,
    fail_on: Sev,
) -> Result<PlanReport, String> {
    let packs = discover::selected(packs.packs()?);
    let mut sources = BTreeMap::<String, Option<(&Pack, &File)>>::new();
    let mut layout_skips = Vec::new();
    for row in rows {
        let (destination, source) = match row {
            PlanRow::File {
                destination,
                source,
            } => (destination, source),
            PlanRow::Skip(skip) => {
                layout_skips.push(skip);
                continue;
            }
        };
        let Some(relative) = destination.strip_prefix("~/") else {
            layout_skips.push(LayoutSkip {
                destination,
                reason: "absolute destination has no known target root",
            });
            continue;
        };
        let matched = discover::match_home(relative, &packs)?;
        match sources.entry(source) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(matched);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                // Unmatched aliases never override a check. The selected pack also
                // determines the version context (one caller assertion per tool).
                if let Some((pack, file)) = matched
                    && let Some((old_pack, old_file)) = entry.get_mut().replace((pack, file))
                    && !(ptr::eq(pack, old_pack) && ptr::eq(file, old_file))
                {
                    return Err(format!(
                        "ambiguous workspace projection for {}",
                        entry.key()
                    ));
                }
            }
        }
    }
    let inputs = sources.into_iter().map(|(source, definition)| {
        let Some((pack, file)) = definition else {
            return Ok(None);
        };
        Ok(Some(Input {
            pack,
            file,
            path: fs.display(&source)?,
            bytes: fs.read_source(&source)?,
        }))
    });
    let (report, status) = report(inputs, versions, fail_on, false)?;
    layout_skips.sort_unstable_by(|a, b| a.destination.cmp(&b.destination));
    Ok(PlanReport {
        report,
        layout_skips,
        status,
    })
}
