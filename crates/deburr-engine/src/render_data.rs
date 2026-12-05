use std::{collections::BTreeMap, sync::Arc};

use deburr_kernel::{
    order::{Key, sort_keys},
    position::{ColumnUnit, LineIndex},
    span::Span,
    verdict::{Kind, Sev, resolve, verdict},
    version::Standing,
};
use deburr_model::report::{Code, Diagnostic, FileRecord, Location};

use crate::walk::Finding;

pub(crate) fn standing_name(standing: Standing) -> &'static str {
    match standing {
        Standing::Verified => "verified",
        Standing::Assumed => "assumed-version",
        Standing::Older | Standing::Newer => "unverified-version",
    }
}

/// The default belongs to the rule, not the user's selected failure threshold.
fn severity(code: Code, standing: Standing) -> Option<Sev> {
    let (kind, base) = match code {
        Code::D001 => (Kind::Deprecated, Sev::Warning),
        Code::D002 => (Kind::NeedsNewer, Sev::Error),
        Code::D003 => (Kind::Removed, Sev::Error),
        Code::K001 => (Kind::UnknownKey, Sev::Error),
        Code::K002 => (Kind::UnknownSection, Sev::Error),
        Code::T001 => (Kind::WrongType, Sev::Error),
        Code::T002 => (Kind::BadValue, Sev::Error),
        Code::S001 | Code::S003 => (Kind::Syntax, Sev::Error),
        Code::I001 => return None, // never a completed report entry
    };
    resolve(
        kind == Kind::Syntax,
        verdict(kind, standing, base),
        None,
        None,
        None,
    )
}

/// Disjoint intervals in input byte order. Section spans can overlap for interleaved
/// tables; treating the entire hull as private is deliberately conservative.
fn merged(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable();
    spans.dedup_by(|next, previous| {
        if next.start() > previous.end() {
            return false;
        }
        *previous = previous.hull(*next);
        true
    });
    spans
}

struct Source<'a> {
    text: &'a str,
    len: u32,
    lines: LineIndex,
    protected: Vec<Span>,
    excerpts: bool,
    safe_lines: BTreeMap<u32, Arc<str>>,
}

impl Source<'_> {
    fn locate(&mut self, span: Span) -> Result<(Location, Option<Arc<str>>), String> {
        let start = self
            .lines
            .locate(self.text.as_bytes(), span.start(), ColumnUnit::Scalars);
        let end = self
            .lines
            .locate(self.text.as_bytes(), span.end(), ColumnUnit::Scalars);
        let one = |n: u32| {
            n.checked_add(1)
                .ok_or("text location exceeds the report bounds")
        };
        let location = Location {
            start: span.start(),
            end: span.end(),
            line: one(start.line)?,
            column: one(start.column)?,
            end_line: one(end.line)?,
            end_column: one(end.column)?,
        };
        if !self.excerpts {
            return Ok((location, None));
        }
        let lo = self.lines.offset(self.len, start.line, 0);
        let hi = self.lines.offset(self.len, location.line, 0);
        let first = self.protected.partition_point(|s| s.end() <= lo);
        if self.protected.get(first).is_some_and(|s| s.start() < hi) {
            return Ok((location, None));
        }
        let range = usize::try_from(lo).ok().zip(usize::try_from(hi).ok());
        let line = range
            .and_then(|(a, b)| self.text.get(a..b))
            .ok_or("DBR-I001: invalid snippet bounds")?;
        let line = line.strip_suffix('\n').unwrap_or(line);
        // A long inline collection may have thousands of findings on the same line.
        // The report retains only one copy of that approved excerpt.
        let snippet = self
            .safe_lines
            .entry(lo)
            .or_insert_with(|| Arc::from(line.strip_suffix('\r').unwrap_or(line)));
        Ok((location, Some(Arc::clone(snippet))))
    }
}

pub(crate) fn project(
    finds: Vec<Finding>,
    file: &FileRecord,
    standing: Standing,
    text: Option<&str>,
    excerpts: bool,
    protected: Vec<Span>,
) -> Result<Vec<Diagnostic>, String> {
    if finds.is_empty() {
        return Ok(Vec::new());
    }
    let mut source = match text {
        Some(text) => Some(Source {
            text,
            len: u32::try_from(text.len())
                .map_err(|e| format!("file exceeds u32 byte bounds: {e}"))?,
            lines: LineIndex::new(text.as_bytes()).ok_or("file exceeds u32 byte bounds")?,
            protected: merged(protected),
            excerpts,
            safe_lines: BTreeMap::new(),
        }),
        None => None,
    };
    let provenance = match &file.tool_version {
        Some(v) => format!("{} {v} ({})", file.tool, file.version_source),
        None => format!(
            "{} version unknown; checked as the newest verified version",
            file.tool
        ),
    };
    let mut out = Vec::with_capacity(finds.len());
    for finding in finds {
        let Some(severity) = severity(finding.code, standing) else {
            continue;
        };
        let (location, snippet) = match (finding.span, &mut source) {
            (Some(span), Some(src)) => {
                let (loc, snippet) = src.locate(span)?;
                (Some(loc), snippet)
            }
            (None, _) => (None, None),
            _ => return Err("DBR-I001: located finding without UTF-8 source".to_owned()),
        };
        let mut notes = vec![provenance.clone()];
        notes.extend(finding.note);
        out.push(Diagnostic {
            code: finding.code,
            severity,
            message: finding.message,
            file: file.path.clone(),
            location,
            snippet,
            notes,
            help: finding.help,
            fix: finding.fix,
            labels: Vec::new(),
            standing: file.standing,
        });
    }
    Ok(out)
}

/// File paths are processed in byte order. Within each file use the kernel order, not
/// the parser's traversal order. Retain the original order for exactly equal keys.
pub(crate) fn order(file_id: u32, findings: Vec<Diagnostic>) -> Result<Vec<Diagnostic>, String> {
    if findings.len() < 2 {
        return Ok(findings);
    }
    let mut keys = Vec::with_capacity(findings.len());
    let mut positions = BTreeMap::<_, Vec<usize>>::new();
    for (i, d) in findings.iter().enumerate().rev() {
        let (start, end) = d.location.map_or((0, 0), |l| (l.start, l.end));
        let code = d.code.rank();
        let msg = d.message.as_bytes();
        positions
            .entry((start, end, code, msg))
            .or_default()
            .push(i);
        keys.push(Key {
            file: file_id,
            start,
            end,
            code,
            message: msg.to_vec(),
        });
    }
    keys.reverse();
    let invalid = "DBR-I001: inconsistent diagnostic ordering";
    let sorted = sort_keys(keys);
    let permutation = sorted
        .iter()
        .map(|k| {
            positions
                .get_mut(&(k.start, k.end, k.code, k.message.as_slice()))
                .and_then(Vec::pop)
                .ok_or(invalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    drop(positions);
    let mut slots: Vec<_> = findings.into_iter().map(Some).collect();
    permutation
        .into_iter()
        .map(|i| {
            slots
                .get_mut(i)
                .and_then(Option::take)
                .ok_or_else(|| invalid.to_owned())
        })
        .collect()
}
