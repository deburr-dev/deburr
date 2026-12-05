use std::collections::BTreeMap;

use deburr_kernel::{
    admit::{Admitted, Digest},
    version::Version,
};
use deburr_syntax::{Format, parse};
use sha2::{Digest as _, Sha256};

use crate::{
    CompiledPack, Coverage, Evidence, File, Manifest, OnUnknown, Pack, PackError, Probe,
    SchemaKind, Source, SourceKind, Tool, Versioning, canonical,
    input::{Input, Result},
    schema,
};

/// Compile author TOML to the portable artifact. Reject syntax recovery before using
/// the tree. This operation neither admits the pack nor inspects ambient engine state.
/// The compiled JSON reader accepts up to 127 nested containers; this same
/// operational bound applies after lowering TOML shorthand and implicit tables.
pub fn compile(text: &str) -> Result<CompiledPack> {
    let (tree, errors) = parse(Format::Toml, text);
    if let Some(error) = errors.into_iter().next() {
        return Err(PackError {
            span: Some(error.span),
            message: error.message.into(),
        });
    }
    let root = tree.node(tree.root).ok_or_else(|| PackError {
        span: None,
        message: "missing TOML document".into(),
    })?;
    let m = manifest(Input::Toml(&tree, root))?;
    Ok(CompiledPack(
        canonical::encoded(&m, canonical::manifest).into_bytes(),
    ))
}

/// Admit **build-trusted embedded bytes** only (not a local-file loader). Verify
/// vocabulary and compatibility as well as byte-for-byte canonical form. Duplicate
/// JSON keys, even identical ones, cannot survive the latter comparison.
pub fn load_embedded(bytes: &'static [u8], engine: &Version) -> Result<Pack> {
    let parsed = serde_json::from_slice(bytes).map_err(|e| PackError {
        span: None,
        message: format!("invalid compiled pack JSON: {e}"),
    })?;
    let input = Input::Json(&parsed);
    let m = manifest(input)?;
    if !m.engine_min.le(engine) {
        return Err(input.error("pack requires a newer engine"));
    }
    if canonical::encoded(&m, canonical::manifest).as_bytes() != bytes {
        return Err(input.error("noncanonical compiled pack bytes"));
    }
    let admitted = Admitted {
        is_local: false,
        revision: m.revision,
        digest: digest(bytes),
    };
    Ok(Pack {
        manifest: m,
        admitted,
    })
}

pub(crate) fn digest(bytes: &[u8]) -> Digest {
    Digest(Sha256::digest(bytes).into())
}

fn identifier(s: &str) -> bool {
    s.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}
fn id_map<T>(v: Input<'_>, decode: impl Fn(Input<'_>) -> Result<T>) -> Result<BTreeMap<String, T>> {
    let o = v.object()?;
    if o.fields.is_empty() {
        return Err(v.error("expected at least one named record"));
    }
    o.fields
        .into_iter()
        .map(|(k, n)| {
            if !identifier(k) {
                return Err(n.key_error("invalid record identifier"));
            }
            Ok((k.to_owned(), decode(n)?))
        })
        .collect()
}
fn manifest(v: Input<'_>) -> Result<Manifest> {
    let mut o = v.object()?;
    let pack = o.need("pack")?;
    if pack.int()? != 1 {
        return Err(pack.error("unsupported pack format"));
    }
    let id = o.need("id")?;
    if !identifier(id.str()?) {
        return Err(id.error("invalid pack identifier"));
    }
    let r = o.need("revision")?;
    let revision = u32::try_from(r.int()?)
        .ok()
        .filter(|i| *i > 0)
        .ok_or_else(|| r.error("revision must be in 1..4294967295"))?;
    let engine_min = o.need("engine_min")?.version()?;
    let tool = tool(o.need("tool")?)?;
    let coverage = coverage(o.need("coverage")?)?;
    let source = id_map(o.need("source")?, source)?;
    let file = id_map(o.need("file")?, |n| file(n, &source))?;
    o.done()?;
    Ok(Manifest {
        id: id.text()?,
        revision,
        engine_min,
        tool,
        coverage,
        source,
        file,
    })
}
fn tool(v: Input<'_>) -> Result<Tool> {
    let mut o = v.object()?;
    let t = Tool {
        upstream: o.need("upstream")?.text()?,
        versioning: o
            .need("versioning")?
            .token(Versioning::parse, "tool versioning")?,
        on_unknown: o
            .need("on-unknown")?
            .token(OnUnknown::parse, "on-unknown behaviour")?,
        probe: o.take("probe").map(probe).transpose()?,
    };
    o.done()?;
    Ok(t)
}
fn probe(v: Input<'_>) -> Result<Probe> {
    let mut o = v.object()?;
    let bin = o.need("bin")?;
    let name = bin.str()?;
    if !name
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric())
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
    {
        return Err(bin.error("invalid probe binary name"));
    }
    let args = o.need("args")?;
    if !matches!(args.str()?, "--version" | "-V" | "version" | "-v") {
        return Err(args.error("unsupported probe argument"));
    }
    o.done()?;
    Ok(Probe {
        bin: name.into(),
        args: args.str()?.into(),
    })
}
fn coverage(v: Input<'_>) -> Result<Coverage> {
    let mut o = v.object()?;
    let pair = o.need("verified")?;
    let items = pair.list()?;
    let [lo, hi] = items.as_slice() else {
        return Err(pair.error("verified needs two endpoints"));
    };
    let lo = lo.version()?;
    let upper = hi.version()?;
    if !lo.le(&upper) {
        return Err(hi.error("verified interval is reversed"));
    }
    let evidence = o
        .need("evidence")?
        .token(Evidence::parse, "coverage evidence")?;
    o.done()?;
    Ok(Coverage {
        verified: [lo, upper],
        evidence,
    })
}

/// Sort on encoded element bytes (not the in-memory Rust value), detecting an
/// alias/repeated member at that member's own span before discarding source order.
pub(crate) fn set<T>(
    v: Input<'_>,
    min: usize,
    mut decode: impl FnMut(Input<'_>) -> Result<T>,
    key: impl Fn(&T) -> String,
) -> Result<Vec<T>> {
    let items = v.list()?;
    if items.len() < min {
        return Err(v.error(format!("expected at least {min} set member(s)")));
    }
    let mut sorted = BTreeMap::new();
    for n in items {
        let item = decode(n)?;
        if sorted.insert(key(&item), item).is_some() {
            return Err(n.error("duplicate set member after normalization"));
        }
    }
    Ok(sorted.into_values().collect())
}
fn strings(v: Input<'_>, valid: fn(&str) -> bool, what: &str) -> Result<Vec<String>> {
    set(
        v,
        1,
        |n| {
            let s = n.str()?;
            if !valid(s) {
                return Err(n.error(format!("invalid {what}")));
            }
            Ok(s.to_owned())
        },
        |s| canonical::encoded(s.as_str(), canonical::string),
    )
}
fn segments(s: &str) -> bool {
    s.split('/').all(|p| !matches!(p, "" | "." | ".."))
}
fn watch_path(s: &str) -> bool {
    segments(s) && !s.contains([':', '#', '\\', '\0'])
}
fn pattern(s: &str) -> bool {
    if !segments(s) || s.contains("**") {
        return false;
    }
    let body = s
        .strip_prefix("{config}/")
        .or_else(|| s.strip_prefix("{home}/"))
        .unwrap_or(s);
    !body.contains(['{', '}', '?', '[', ']', '\\', '\0'])
        && !body.starts_with('~')
        && !body.split('$').skip(1).any(|tail| {
            tail.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'('))
        })
}
fn source(v: Input<'_>) -> Result<Source> {
    let mut o = v.object()?;
    let kind = o.need("kind")?.token(SourceKind::parse, "source kind")?;
    let rev = o.need("rev")?;
    let name = rev.str()?;
    // Resolve nothing offline: review establishes that a short name really is an
    // immutable release tag. Explicit branch refs and symbolic revisions are not pins.
    let tag = name.strip_prefix("refs/tags/").unwrap_or(name);
    if tag.is_empty()
        || tag.ends_with('.')
        || tag
            .split('/')
            .any(|part| part.is_empty() || part.starts_with('.') || part.ends_with(".lock"))
        || matches!(name, "HEAD" | "main" | "master" | "@")
        || (name.starts_with("refs/") && !name.starts_with("refs/tags/"))
        || name.contains(['~', '^', ':', '?', '*', '[', '\\'])
        || name.contains("@{")
        || name.contains("..")
        || name.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(rev.error("expected a pinned commit or release tag"));
    }
    let watch = strings(o.need("watch")?, watch_path, "watched path")?;
    o.done()?;
    Ok(Source {
        kind,
        rev: name.to_owned(),
        watch,
    })
}
fn file(v: Input<'_>, sources: &BTreeMap<String, Source>) -> Result<File> {
    let mut o = v.object()?;
    let format = o.need("format")?;
    if format.str()? != "toml" {
        return Err(format.error("unsupported config format"));
    }
    let patterns = strings(o.need("match")?, pattern, "file match pattern")?;
    let declaration = o.need("root")?;
    let root = schema::root(declaration, sources)?;
    if !matches!(root.kind, SchemaKind::Table { .. }) {
        return Err(declaration.error("file root must be a table schema"));
    }
    o.done()?;
    Ok(File {
        format: Format::Toml,
        patterns,
        root,
    })
}
