//! Completed diagnostics/v1 data. Only a producer-approved excerpt can reach the human renderer.

use std::sync::Arc;

use deburr_kernel::verdict::Sev;
use serde_json::{Value, json};

pub struct Rule {
    pub code: Code,
    pub printed: &'static str,
    pub slug: &'static str,
    pub description: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/rules.rs"));

impl Code {
    pub fn as_str(self) -> &'static str {
        self.rule().printed
    }
}

pub fn rule(name: &str) -> Option<&'static Rule> {
    RULES.iter().copied().find(|rule| {
        rule.printed == name || rule.slug == name || rule.printed.strip_prefix("DBR-") == Some(name)
    })
}

#[derive(Debug)]
pub struct PackRecord {
    pub id: String,
    pub revision: u32,
    pub sha256: String,
    pub source: &'static str,
}

#[derive(Debug)]
pub struct FileRecord {
    pub path: String,
    pub tool: String,
    pub pack_revision: u32,
    pub tool_version: Option<String>,
    pub version_source: &'static str,
    pub standing: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub start: u32,
    pub end: u32,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

#[derive(Debug)]
pub struct Edit {
    pub start: u32,
    pub end: u32,
    pub text: String,
}
#[derive(Debug)]
pub struct Fix {
    pub applicability: &'static str,
    pub edits: Vec<Edit>,
}
#[derive(Debug)]
pub struct Label {
    pub start: u32,
    pub end: u32,
    pub message: String,
}
#[derive(Debug)]
pub struct Diagnostic {
    pub code: Code,
    pub severity: Sev,
    pub message: String,
    pub file: String,
    pub location: Option<Location>,
    /// First line only, absent when unsafe. Never serialized into diagnostics/v1.
    pub snippet: Option<Arc<str>>,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub help: Option<String>,
    pub fix: Option<Fix>,
    pub standing: &'static str,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
    pub files_checked: usize,
}

#[derive(Debug)]
pub struct Report {
    pub schema: &'static str,
    pub engine: &'static str,
    pub packs: Vec<PackRecord>,
    pub files: Vec<FileRecord>,
    pub diagnostics: Vec<Diagnostic>,
    pub skipped: usize,
    pub summary: Summary,
}

pub fn severity_name(severity: Sev) -> &'static str {
    match severity {
        Sev::Error => "error",
        Sev::Warning => "warning",
        Sev::Info => "info",
    }
}

impl Diagnostic {
    fn json(&self) -> Value {
        let loc = self.location;
        let labels: Vec<_> = self
            .labels
            .iter()
            .map(|l| json!({"start":l.start,"end":l.end,"message":l.message}))
            .collect();
        let fix = self.fix.as_ref().map(|fix| {
            let edits: Vec<_> = fix
                .edits
                .iter()
                .map(|e| json!({"start":e.start,"end":e.end,"text":e.text}))
                .collect();
            json!({"applicability":fix.applicability,"edits":edits})
        });
        json!({"code":self.code.as_str(),"rule":self.code.rule().slug,"severity":severity_name(self.severity),
            "message":self.message,"file":self.file,"start":loc.map(|p| p.start),"end":loc.map(|p| p.end),
            "line":loc.map(|p| p.line),"column":loc.map(|p| p.column),"end_line":loc.map(|p| p.end_line),
            "end_column":loc.map(|p| p.end_column),"labels":labels,"notes":self.notes,"help":self.help,
            "fix":fix,"standing":self.standing})
    }
}

impl Report {
    pub fn json(&self) -> Value {
        let packs: Vec<_> = self
            .packs
            .iter()
            .map(|p| json!({"id":p.id,"revision":p.revision,"sha256":p.sha256,"source":p.source}))
            .collect();
        let files: Vec<_> = self.files.iter().map(|f| json!({"path":f.path,"tool":f.tool,"pack_revision":f.pack_revision,"tool_version":f.tool_version,"version_source":f.version_source,"standing":f.standing})).collect();
        let diagnostics: Vec<_> = self.diagnostics.iter().map(Diagnostic::json).collect();
        json!({"schema":self.schema,"engine":self.engine,"packs":packs,"files":files,"diagnostics":diagnostics,
            "skipped":self.skipped,"summary":{"errors":self.summary.errors,"warnings":self.summary.warnings,
                "infos":self.summary.infos,"files_checked":self.summary.files_checked}})
    }
}
