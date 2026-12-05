use crate::CheckArgs;
use annotate_snippets::{AnnotationKind, Group, Level, Origin, Renderer, Snippet};
use deburr_engine::{FsRead, Layout, LayoutSkip, PackSource, PlanRow, WorkspaceRead};
use deburr_kernel::{verdict::Sev, version::Version};
use deburr_model::report::{Diagnostic, Report, rule};
use std::{
    borrow::Cow,
    collections::BTreeSet,
    io::{self, Write},
};

fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A single terminal field, never an extra line, escape sequence, or bidi override.
pub fn safe_text(text: &str) -> Cow<'_, str> {
    if !text.chars().any(unsafe_char) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if unsafe_char(c) {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

fn write_error(e: io::Error) -> String {
    format!("cannot write output: {e}")
}

pub fn explain(code: &str, out: &mut impl Write) -> Result<(), String> {
    let rule = rule(code).ok_or("unknown rule code; use its DBR- code or rule name")?;
    writeln!(
        out,
        "{} ({})\n{}",
        rule.printed, rule.slug, rule.description
    )
    .map_err(write_error)
}

fn version(v: &Version) -> String {
    let mut s = String::new();
    for part in v.components() {
        if !s.is_empty() {
            s.push('.');
        }
        // Formatting into a String has no error path.
        s.push_str(&part.to_string());
    }
    s
}

pub fn packs(source: &impl PackSource, out: &mut impl Write) -> Result<(), String> {
    for pack in source.packs()? {
        let m = pack.manifest();
        let [lo, hi] = &m.coverage.verified;
        writeln!(
            out,
            "{} r{} sha256:{} (embedded); {} verified {}..{}",
            m.id,
            m.revision,
            pack.sha256(),
            m.coverage.evidence.as_str(),
            version(lo),
            version(hi)
        )
        .map_err(write_error)?;
    }
    Ok(())
}

pub fn check(
    fs: &impl FsRead,
    packs: &impl PackSource,
    layout: &Layout,
    args: &CheckArgs,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
    color: bool,
) -> Result<u8, String> {
    let (report, status) =
        deburr_engine::check(fs, packs, layout, &args.paths, &args.versions, args.fail_on)?;
    output(&report, None, args.json, stdout, stderr, color)?;
    Ok(status)
}

/// Render a single completed read-only workspace projection, or emit no report.
///
/// # Errors
/// Pack, projection and source refusals, or a write error on the chosen stream.
pub fn check_plan(
    fs: &impl WorkspaceRead,
    packs: &impl PackSource,
    rows: Vec<PlanRow>,
    args: &CheckArgs,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
    color: bool,
) -> Result<u8, String> {
    let plan = deburr_engine::check_plan(fs, packs, rows, &args.versions, args.fail_on)?;
    output(
        &plan.report,
        Some(&plan.layout_skips),
        args.json,
        stdout,
        stderr,
        color,
    )?;
    Ok(plan.status)
}

fn output(
    report: &Report,
    skips: Option<&[LayoutSkip]>,
    json: bool,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
    color: bool,
) -> Result<(), String> {
    if json {
        let mut frame = report.json();
        if let Some(skips) = skips {
            let object = frame
                .as_object_mut()
                .ok_or("diagnostics v1 requires an object")?;
            object.insert(
                "layout_skips".into(),
                skips
                    .iter()
                    .map(|s| serde_json::json!({"destination":s.destination,"reason":s.reason}))
                    .collect(),
            );
        }
        serde_json::to_writer(&mut *stdout, &frame)
            .map_err(|e| format!("cannot write diagnostics: {e}"))?;
        stdout.write_all(b"\n").map_err(write_error)?;
    } else {
        if let Some(skips) = skips {
            for skip in skips {
                writeln!(
                    stderr,
                    "skipping {}: {}",
                    safe_text(&skip.destination),
                    safe_text(skip.reason)
                )
                .map_err(write_error)?;
            }
        }
        human(report, stderr, color).map_err(write_error)?;
    }
    Ok(())
}

fn scalar_offset(line: &str, column: usize) -> usize {
    line.char_indices()
        .nth(column.saturating_sub(1))
        .map_or(line.len(), |(i, _)| i)
}

fn located<'a>(
    group: Group<'a>,
    path: &'a str,
    location: Option<deburr_model::report::Location>,
    snippet: Option<&'a str>,
) -> Group<'a> {
    let Some(loc) = location else {
        return group.element(Origin::path(safe_text(path)));
    };
    let line = usize::try_from(loc.line).unwrap_or(usize::MAX);
    let column = usize::try_from(loc.column).unwrap_or(usize::MAX);
    let origin = Origin::path(safe_text(path)).line(line).char_column(column);
    if let Some(src) = snippet {
        let start = scalar_offset(src, usize::try_from(loc.column).unwrap_or(usize::MAX));
        let end = if loc.line == loc.end_line {
            scalar_offset(src, usize::try_from(loc.end_column).unwrap_or(usize::MAX))
        } else {
            src.len()
        };
        let mut annotation = start..end;
        let safe = safe_text(src);
        if matches!(safe, Cow::Owned(_)) {
            // Terminal escapes can widen a character. Only the display range is remapped.
            annotation = safe_text(src.get(..start).unwrap_or(src)).len()
                ..safe_text(src.get(..end).unwrap_or(src)).len();
        }
        let changed_prefix = annotation.start != start;
        let snippet = Snippet::source(safe)
            .line_start(line)
            .annotation(AnnotationKind::Primary.span(annotation));
        if changed_prefix {
            group.element(origin).element(snippet)
        } else {
            group.element(snippet.path(safe_text(path)))
        }
    } else {
        group.element(origin)
    }
}

/// Author manifests are compiled at build time, but use the CLI's normal source display.
pub fn pack_error(path: &str, source: &str, error: &deburr_model::PackError) -> String {
    use deburr_kernel::position::{ColumnUnit, LineIndex};
    use deburr_model::report::Location;
    let place = error.span.and_then(|span| {
        let lines = LineIndex::new(source.as_bytes())?;
        let start = lines.locate(source.as_bytes(), span.start(), ColumnUnit::Scalars);
        let end = lines.locate(source.as_bytes(), span.end(), ColumnUnit::Scalars);
        let location = Location {
            start: span.start(),
            end: span.end(),
            line: start.line.checked_add(1)?,
            column: start.column.checked_add(1)?,
            end_line: end.line.checked_add(1)?,
            end_column: end.column.checked_add(1)?,
        };
        let len = u32::try_from(source.len()).ok()?;
        let lo = usize::try_from(lines.offset(len, start.line, 0)).ok()?;
        let hi = usize::try_from(lines.offset(len, location.line, 0)).ok()?;
        Some((location, source.get(lo..hi)?.trim_end_matches(['\r', '\n'])))
    });
    let group = Group::with_title(Level::ERROR.primary_title(safe_text(&error.message)));
    Renderer::plain()
        .render(&[located(group, path, place.map(|p| p.0), place.map(|p| p.1))])
        .to_string()
}

fn message(d: &Diagnostic) -> Group<'_> {
    let level = match d.severity {
        Sev::Error => Level::ERROR,
        Sev::Warning => Level::WARNING,
        Sev::Info => Level::INFO,
    };
    let title = level
        .primary_title(safe_text(&d.message))
        .id(d.code.as_str());
    let mut group = located(
        Group::with_title(title),
        &d.file,
        d.location,
        d.snippet.as_deref(),
    );
    for label in &d.labels {
        group = group.element(Level::NOTE.message(format!(
            "bytes {}..{}: {}",
            label.start,
            label.end,
            safe_text(&label.message)
        )));
    }
    for note in &d.notes {
        group = group.element(Level::NOTE.message(safe_text(note)));
    }
    if let Some(help) = &d.help {
        group = group.element(Level::HELP.message(safe_text(help)));
    }
    group
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn human(report: &Report, out: &mut impl Write, color: bool) -> io::Result<()> {
    let renderer = if color {
        Renderer::styled()
    } else {
        Renderer::plain()
    };
    for d in &report.diagnostics {
        writeln!(out, "{}\n", renderer.render(&[message(d)]))?;
    }
    let s = &report.summary;
    writeln!(
        out,
        "{} checked; {}, {}, {}; {} skipped",
        count(s.files_checked, "file"),
        count(s.errors, "error"),
        count(s.warnings, "warning"),
        count(s.infos, "info"),
        report.skipped
    )?;
    let mut seen = BTreeSet::new();
    for file in &report.files {
        if !seen.insert((
            &file.tool,
            &file.tool_version,
            file.version_source,
            file.standing,
        )) {
            continue;
        }
        let pack = report
            .packs
            .binary_search_by(|p| p.id.cmp(&file.tool))
            .ok()
            .and_then(|i| report.packs.get(i))
            .ok_or_else(|| io::Error::other("DBR-I001: file references absent pack"))?;
        writeln!(
            out,
            "{} {} ({}, {}); pack {} r{} sha256:{} ({})",
            file.tool,
            safe_text(file.tool_version.as_deref().unwrap_or("unknown")),
            file.version_source,
            file.standing,
            pack.id,
            pack.revision,
            pack.sha256,
            pack.source
        )?;
    }
    Ok(())
}
