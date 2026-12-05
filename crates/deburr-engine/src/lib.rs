//! Offline checker. Paths and admitted packs arrive through explicit capabilities; the
//! engine has no ambient filesystem, command execution, clock, write or network port.

use std::collections::{BTreeMap, BTreeSet};

use deburr_kernel::{
    exit::exit_status,
    verdict::Sev,
    version::{Version, standing},
};
use deburr_model::{
    File, Pack,
    report::{Code, Diagnostic, FileRecord, PackRecord, Report, Summary},
};

mod discover;
mod plan;
mod render_data;
mod walk;

pub use discover::Layout;
pub use plan::{LayoutSkip, PlanReport, PlanRow, WorkspaceRead, check_plan};

/// Enumerate distinct, regular files and read their original bytes without writes.
/// Missing/unreadable explicit paths and partial directory enumeration are errors.
/// Paths are normalized lossless UTF-8, absolute or relative to `Layout::project`.
pub trait FsRead {
    /// Expand explicit roots into normalized UTF-8 file paths.
    /// # Errors
    /// Any missing, unreadable or unrepresentable input makes discovery incomplete.
    fn discover(&self, paths: &[String]) -> Result<Vec<String>, String>;
    /// Read one discovered file without changing it.
    /// # Errors
    /// Refuse unreadable, oversized or unavailable content rather than checking a prefix.
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
}

/// No raw manifests: only structurally valid, admitted packs can enter a walk.
pub trait PackSource {
    /// Borrow the available definitions after validation and admission.
    /// # Errors
    /// Refused or unreadable definitions cannot be silently omitted.
    fn packs(&self) -> Result<&[Pack], String>;
}

fn check_file(
    pack: &Pack,
    file: &File,
    path: String,
    bytes: &[u8],
    caller: Option<&String>,
    fixes: bool,
) -> Result<(FileRecord, Vec<Diagnostic>), String> {
    u32::try_from(bytes.len()).map_err(|e| format!("{path} exceeds u32 byte bounds: {e}"))?;
    let manifest = pack.manifest();
    let [lo, hi] = &manifest.coverage.verified;
    let version = caller.and_then(|v| Version::parse(v.as_bytes()));
    let status = standing(version.as_ref(), lo, hi);
    let record = FileRecord {
        path,
        tool: manifest.id.clone(),
        pack_revision: manifest.revision,
        tool_version: version.as_ref().and(caller).cloned(),
        version_source: if version.is_some() {
            "caller"
        } else {
            "unknown"
        },
        standing: render_data::standing_name(status),
    };
    let text = std::str::from_utf8(bytes).ok();
    let (finds, protected, excerpts) = match text {
        None => (
            vec![walk::Finding::new(
                Code::S003,
                None,
                "file is not valid UTF-8",
            )],
            Vec::new(),
            false,
        ),
        Some(text) => {
            let (tree, errors) = deburr_syntax::parse(file.format, text);
            if errors.is_empty() {
                let walk =
                    walk::Walk::run(&tree, &file.root, version.as_ref().unwrap_or(hi), fixes)?;
                (walk.finds, walk.protected, true)
            } else {
                // Recovery can reinterpret private text as ordinary keys. Do not generate
                // messages, fixes, or snippets from a tree whose labels cannot be trusted.
                let findings = errors
                    .into_iter()
                    .map(|error| {
                        walk::Finding::new(Code::S001, Some(error.span), "invalid TOML syntax")
                    })
                    .collect();
                (findings, Vec::new(), false)
            }
        }
    };
    let findings = render_data::project(finds, &record, status, text, excerpts, protected)?;
    Ok((record, findings))
}

/// Report a completed run only after all requested inputs and packs have succeeded.
/// `fail_on` influences the status but never filters findings. In 0.1 only
/// caller-supplied versions are consulted; absent/invalid versions are assumed.
///
/// # Errors
/// Discovery, read, pack admission, ambiguous matches and internal failures return
/// an error instead of a partial report. Syntax and rule findings are completed runs.
#[tauten::effects(fs_read, fail)]
pub fn check(
    fs: &impl FsRead,
    packs: &impl PackSource,
    layout: &Layout,
    paths: &[String],
    versions: &BTreeMap<String, String>,
    fail_on: Sev,
) -> Result<(Report, u8), String> {
    let selected = discover::selected(packs.packs()?);
    let mut paths = fs.discover(paths)?;
    paths.sort_unstable();
    paths.dedup();
    let inputs = paths.into_iter().map(|path| {
        let Some((pack, file)) = discover::match_file(&path, layout, &selected)? else {
            return Ok(None);
        };
        let bytes = fs.read(&path)?;
        Ok(Some(Input {
            pack,
            file,
            path,
            bytes,
        }))
    });
    report(inputs, versions, fail_on, true)
}

struct Input<'a> {
    pack: &'a Pack,
    file: &'a File,
    path: String,
    bytes: Vec<u8>,
}

/// Consume one input at a time in source path order. `None` is a distinct unmatched file.
fn report<'a>(
    inputs: impl Iterator<Item = Result<Option<Input<'a>>, String>>,
    versions: &BTreeMap<String, String>,
    fail_on: Sev,
    fixes: bool,
) -> Result<(Report, u8), String> {
    let mut report = Report {
        schema: "deburr.diagnostics/v1",
        engine: env!("CARGO_PKG_VERSION"),
        packs: Vec::new(),
        files: Vec::new(),
        diagnostics: Vec::new(),
        skipped: 0,
        summary: Summary::default(),
    };
    let mut used = BTreeSet::new();
    let mut highest = None;
    for input in inputs {
        let Some(Input {
            pack,
            file,
            path,
            bytes,
        }) = input?
        else {
            // Bounded by the number of distinct sources.
            report.skipped = report.skipped.saturating_add(1);
            continue;
        };
        let id = u32::try_from(report.files.len())
            .map_err(|e| format!("too many checked files: {e}"))?;
        let manifest = pack.manifest();
        let (record, diagnostics) =
            check_file(pack, file, path, &bytes, versions.get(&manifest.id), fixes)?;
        for d in &diagnostics {
            highest = Some(highest.map_or(d.severity, |s: Sev| s.max(d.severity)));
            let count = match d.severity {
                Sev::Error => &mut report.summary.errors,
                Sev::Warning => &mut report.summary.warnings,
                Sev::Info => &mut report.summary.infos,
            };
            // Bounded by the number of findings held by this report.
            *count = count.saturating_add(1);
        }
        report
            .diagnostics
            .extend(render_data::order(id, diagnostics)?);
        report.files.push(record);
        if used.insert(manifest.id.as_str()) {
            report.packs.push(PackRecord {
                id: manifest.id.clone(),
                revision: manifest.revision,
                sha256: pack.sha256(),
                source: if pack.admission().is_local {
                    "local"
                } else {
                    "embedded"
                },
            });
        }
    }
    report.packs.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    report.summary.files_checked = report.files.len();
    Ok((report, exit_status(fail_on, highest.as_slice(), false)))
}
