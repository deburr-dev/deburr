//! Format 1 has its own escaping (not JSON.stringify or serde_json defaults).
//! Emit directly from typed data. Struct members below are in decoded UTF-8 order;
//! dynamic object keys are BTreeMap keys, not escaped strings.
use crate::{
    Coverage, Deprecation, File, Literal, Manifest, Probe, Schema, SchemaKind, Source, Tool,
};
use deburr_kernel::version::Version;
use deburr_syntax::Format;
use std::collections::BTreeMap;

pub(crate) type Encoder<T> = fn(&mut String, &T);

pub(crate) fn encoded<T: ?Sized>(value: &T, emit: fn(&mut String, &T)) -> String {
    let mut out = String::new();
    emit(&mut out, value);
    out
}

pub(crate) fn hex_byte(out: &mut String, byte: u32) {
    out.extend(char::from_digit((byte >> 4) & 15, 16));
    out.extend(char::from_digit(byte & 15, 16));
}

pub(crate) fn string(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\0'..='\u{1f}' => {
                out.push_str("\\u00");
                hex_byte(out, u32::from(c));
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}
struct Fields<'a> {
    out: &'a mut String,
    first: bool,
}
impl Fields<'_> {
    fn field(&mut self, key: &str, value: impl FnOnce(&mut String)) {
        if !self.first {
            self.out.push(',');
        }
        self.first = false;
        string(self.out, key);
        self.out.push(':');
        value(self.out);
    }
    fn text(&mut self, key: &str, s: &str) {
        self.field(key, |o| string(o, s));
    }
}
fn object(out: &mut String, f: impl FnOnce(&mut Fields<'_>)) {
    out.push('{');
    f(&mut Fields { out, first: true });
    out.push('}');
}
fn map<T>(out: &mut String, m: &BTreeMap<String, T>, emit: Encoder<T>) {
    object(out, |o| {
        for (k, v) in m {
            o.field(k, |s| emit(s, v));
        }
    });
}
fn list<T>(out: &mut String, vs: &[T], emit: impl Fn(&mut String, &T)) {
    out.push('[');
    for (i, v) in vs.iter().enumerate() {
        if i != 0 {
            out.push(',');
        }
        emit(out, v);
    }
    out.push(']');
}
fn strings(out: &mut String, vs: &[String]) {
    list(out, vs, |o, s| string(o, s));
}
fn version(out: &mut String, v: &Version) {
    out.push('"');
    let mut parts = v.components();
    while let [rest @ .., 0] = parts {
        parts = rest;
    }
    if parts.is_empty() {
        out.push('0');
    }
    for (i, n) in parts.iter().enumerate() {
        if i != 0 {
            out.push('.');
        }
        out.push_str(itoa::Buffer::new().format(*n));
    }
    out.push('"');
}
pub(crate) fn manifest(out: &mut String, m: &Manifest) {
    object(out, |o| {
        o.field("coverage", |s| coverage(s, &m.coverage));
        o.field("engine_min", |s| version(s, &m.engine_min));
        o.field("file", |s| map(s, &m.file, file));
        o.text("id", &m.id);
        o.field("pack", |s| s.push('1'));
        o.field("revision", |s| {
            s.push_str(itoa::Buffer::new().format(m.revision))
        });
        o.field("source", |s| map(s, &m.source, source));
        o.field("tool", |s| tool(s, &m.tool));
    });
}
fn coverage(out: &mut String, c: &Coverage) {
    object(out, |o| {
        o.text("evidence", c.evidence.as_str());
        o.field("verified", |s| list(s, &c.verified, version));
    });
}
fn source(out: &mut String, v: &Source) {
    object(out, |o| {
        o.text("kind", v.kind.as_str());
        o.text("rev", &v.rev);
        o.field("watch", |s| strings(s, &v.watch));
    });
}
fn probe(out: &mut String, p: &Probe) {
    object(out, |o| {
        o.text("args", &p.args);
        o.text("bin", &p.bin);
    });
}
fn tool(out: &mut String, t: &Tool) {
    object(out, |o| {
        o.text("on-unknown", t.on_unknown.as_str());
        if let Some(p) = &t.probe {
            o.field("probe", |s| probe(s, p));
        }
        o.text("upstream", &t.upstream);
        o.text("versioning", t.versioning.as_str());
    });
}
fn file(out: &mut String, f: &File) {
    object(out, |o| {
        o.text(
            "format",
            match f.format {
                Format::Toml => "toml",
            },
        );
        o.field("match", |s| strings(s, &f.patterns));
        o.field("root", |s| schema(s, &f.root));
    });
}
pub(crate) fn literal(out: &mut String, v: &Literal) {
    match v {
        Literal::Int(i) => out.push_str(itoa::Buffer::new().format(*i)),
        Literal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Literal::String(s) => string(out, s),
    }
}
fn deprecated(out: &mut String, d: &Deprecation) {
    object(out, |o| {
        if let Some(n) = &d.note {
            o.text("note", n);
        }
        o.field("since", |s| version(s, &d.since));
        if let Some(path) = &d.replacement {
            o.field("use", |s| strings(s, path));
        }
    });
}
pub(crate) fn schema(out: &mut String, v: &Schema) {
    use SchemaKind as K;
    object(out, |o| {
        if let K::Any(alts) = &v.kind {
            o.field("any", |s| list(s, alts, schema));
        }
        if let Some(d) = &v.deprecated {
            o.field("deprecated", |s| deprecated(s, d));
        }
        if let Some(d) = &v.doc {
            o.text("doc", d);
        }
        if let K::Table { each: Some(e), .. } = &v.kind {
            o.field("each", |s| schema(s, e));
        }
        if let K::Enum(choices) = &v.kind {
            o.field("enum", |s| list(s, choices, literal));
        }
        if let K::Item(i) = &v.kind {
            o.field("item", |s| schema(s, i));
        }
        if let K::Table { keys, .. } = &v.kind
            && !keys.is_empty()
        {
            o.field("key", |s| map(s, keys, schema));
        }
        if let K::Int { min, max } = &v.kind {
            if let Some(i) = max {
                o.field("max", |s| s.push_str(itoa::Buffer::new().format(*i)));
            }
            if let Some(i) = min {
                o.field("min", |s| s.push_str(itoa::Buffer::new().format(*i)));
            }
        }
        if let Some(r) = &v.removed {
            o.field("removed", |s| version(s, r));
        }
        if v.secret {
            o.field("secret", |s| s.push_str("true"));
        }
        if let Some(i) = &v.since {
            o.field("since", |s| version(s, i));
        }
        if let Some(src) = &v.src {
            o.text("src", src);
        }
        let token = match &v.kind {
            K::Bool => "bool",
            K::Int { .. } => "int",
            K::Float => "float",
            K::String => "string",
            K::Datetime => "datetime",
            K::Null => "null",
            K::Table { .. } => "table",
            K::Free => "free",
            K::Any(_) | K::Enum(_) | K::Item(_) => return,
        };
        o.text("type", token);
    });
}
