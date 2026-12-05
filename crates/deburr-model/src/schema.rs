use std::collections::BTreeMap;
use std::mem::discriminant;

use crate::{
    Deprecation, Schema, SchemaKind as K, Source, canonical,
    compiler::set,
    input::{Input, Object, Result},
};

type Sources = BTreeMap<String, Source>;

// serde_json starts with 128 and refuses the container that consumes its last
// level. Count *canonical JSON containers*, including implicit/shorthand ones,
// so a successful compilation cannot produce an artifact its reader cannot open.
const MAX_DEPTH: usize = 127;
fn depth_ok(v: Input<'_>, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH {
        Err(v.error("compiled pack exceeds JSON reader nesting limit"))
    } else {
        Ok(())
    }
}
#[derive(Clone, Copy)]
struct Position {
    field: bool,
    in_union: bool,
    depth: usize,
}
impl Position {
    fn child(self, field: bool, in_union: bool, levels: usize) -> Self {
        Self {
            field,
            in_union: self.in_union || in_union,
            depth: self.depth.saturating_add(levels),
        }
    }
}

pub(crate) fn root(n: Input<'_>, sources: &Sources) -> Result<Schema> {
    let s = decode(
        n,
        sources,
        Position {
            field: false,
            in_union: false,
            depth: 4,
        },
    )?;
    if s.src.is_none() {
        return Err(n.error("file root needs a source citation"));
    }
    Ok(s)
}
fn token(n: Input<'_>, s: &str) -> Result<K> {
    match s {
        "bool" => Ok(K::Bool),
        "int" => Ok(K::Int {
            min: None,
            max: None,
        }),
        "float" => Ok(K::Float),
        "string" => Ok(K::String),
        "datetime" => Ok(K::Datetime),
        "null" => Ok(K::Null),
        "table" => Ok(K::Table {
            keys: BTreeMap::new(),
            each: None,
        }),
        "free" => Ok(K::Free),
        _ => Err(n.error("unsupported schema type")),
    }
}
fn shorthand(n: Input<'_>, mut s: &str, pos: Position) -> Result<Schema> {
    let mut items = 0usize;
    while let Some(inner) = s.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        items = items.saturating_add(1);
        depth_ok(n, pos.depth.saturating_add(items))?;
        s = inner;
    }
    let mut schema = Schema::bare(token(n, s)?);
    for _ in 0..items {
        schema = Schema::bare(K::Item(Box::new(schema)));
    }
    Ok(schema)
}
fn citation(n: Input<'_>, sources: &Sources) -> Result<String> {
    let text = n.str()?;
    let valid = text.split_once(':').is_some_and(|(id, reference)| {
        let path = match reference.split_once('#') {
            Some((_, "")) => return false,
            Some((p, _)) => p,
            None => reference,
        };
        sources
            .get(id)
            .is_some_and(|s| s.watch.iter().any(|p| p == path))
    });
    if !valid {
        return Err(n.error("citation must name a watched path in a declared source, with a nonempty anchor if present"));
    }
    Ok(text.to_owned())
}
fn decode(n: Input<'_>, sources: &Sources, pos: Position) -> Result<Schema> {
    depth_ok(n, pos.depth)?;
    if let Some(s) = n.as_str() {
        return shorthand(n, s, pos);
    }
    let mut o = n.object()?;
    let src = o.take("src").map(|v| citation(v, sources)).transpose()?;
    let kind = constructor(&mut o, sources, pos, src.is_some())?;
    let mut schema = Schema::bare(kind);
    schema.src = src;
    if pos.field && !pos.in_union {
        annotations(&mut schema, &mut o, pos)?;
    }
    o.done()?;
    Ok(schema)
}
fn constructor(o: &mut Object<'_>, sources: &Sources, pos: Position, cited: bool) -> Result<K> {
    // Taking just one constructor lets done() point exactly at any conflicting one.
    if let Some(t) = o.take("type") {
        return match token(t, t.str()?)? {
            K::Int { .. } => integer(o),
            K::Table { .. } => table(o, sources, pos, cited),
            kind @ (K::Bool
            | K::Float
            | K::String
            | K::Datetime
            | K::Null
            | K::Free
            | K::Item(_)
            | K::Enum(_)
            | K::Any(_)) => Ok(kind),
        };
    }
    if let Some(e) = o.take("enum") {
        depth_ok(e, pos.depth.saturating_add(1))?;
        return enumeration(e);
    }
    if let Some(any) = o.take("any") {
        let child = pos.child(false, true, 2);
        return Ok(K::Any(set(
            any,
            2,
            |v| decode(v, sources, child),
            |v| canonical::encoded(v, canonical::schema),
        )?));
    }
    if let Some(item) = o.take("item") {
        return Ok(K::Item(Box::new(decode(
            item,
            sources,
            pos.child(false, false, 1),
        )?)));
    }
    if ["key", "each", "open"]
        .iter()
        .any(|k| o.fields.contains_key(k))
    {
        return table(o, sources, pos, cited);
    }
    Err(o.input.error("schema needs exactly one constructor"))
}
fn integer(o: &mut Object<'_>) -> Result<K> {
    let min = o.take("min").map(Input::int).transpose()?;
    let bound = o.take("max");
    let max = bound.map(Input::int).transpose()?;
    if let (Some(lo), Some(hi), Some(n)) = (min, max, bound)
        && hi < lo
    {
        return Err(n.error("integer maximum is below minimum"));
    }
    Ok(K::Int { min, max })
}
fn table(o: &mut Object<'_>, sources: &Sources, pos: Position, cited: bool) -> Result<K> {
    let mut keys = BTreeMap::new();
    if let Some(n) = o.take("key") {
        if !cited {
            return Err(n.key_error("table declaring keys needs its own citation"));
        }
        for (k, v) in n.object()?.fields {
            keys.insert(k.to_owned(), decode(v, sources, pos.child(true, false, 2))?);
        }
    }
    let mut each = None;
    if let Some(n) = o.take("each") {
        let field = decode(n, sources, pos.child(true, false, 1))?;
        if !cited && !matches!(field.kind, K::Free) {
            return Err(n.key_error("table declaring a non-free fallback needs its own citation"));
        }
        each = Some(Box::new(field));
    }
    if let Some(open) = o.take("open") {
        if each.is_some() {
            return Err(open.key_error("open and each cannot be combined"));
        }
        if open.bool()? {
            depth_ok(open, pos.depth.saturating_add(1))?;
            each = Some(Box::new(Schema::bare(K::Free)));
        }
    }
    Ok(K::Table { keys, each })
}
fn enumeration(v: Input<'_>) -> Result<K> {
    let mut kind = None;
    let values = set(
        v,
        1,
        |n| {
            let literal = n.literal()?;
            let tag = discriminant(&literal);
            if kind.replace(tag).is_some_and(|prior| prior != tag) {
                return Err(n.error("enum members must have one literal kind"));
            }
            Ok(literal)
        },
        |lit| canonical::encoded(lit, canonical::literal),
    )?;
    Ok(K::Enum(values))
}
fn annotations(s: &mut Schema, o: &mut Object<'_>, pos: Position) -> Result<()> {
    s.doc = o.take("doc").map(Input::text).transpose()?;
    s.secret = o
        .take("secret")
        .map(Input::bool)
        .transpose()?
        .unwrap_or(false);
    if matches!(s.kind, K::Free) {
        return Ok(());
    } // Lifecycle members will fail done().
    s.since = o.take("since").map(Input::version).transpose()?;
    let upper = o.take("removed");
    s.removed = upper.map(Input::version).transpose()?;
    if let (Some(lo), Some(hi), Some(at)) = (&s.since, &s.removed, upper)
        && hi.le(lo)
    {
        return Err(at.error("removed must be strictly after since"));
    }
    if let Some(n) = o.take("deprecated") {
        depth_ok(n, pos.depth.saturating_add(1))?;
        let mut d = n.object()?;
        let start = d.need("since")?;
        let since = start.version()?;
        if s.since.as_ref().is_some_and(|lo| !lo.le(&since))
            || s.removed.as_ref().is_some_and(|hi| hi.le(&since))
        {
            return Err(start.error("deprecation starts outside the field lifetime"));
        }
        let note = d.take("note").map(Input::text).transpose()?;
        let replacement = d
            .take("use")
            .map(|n| {
                depth_ok(n, pos.depth.saturating_add(2))?;
                let items = n.list()?;
                if items.is_empty() {
                    return Err(n.error("replacement requires at least one key segment"));
                }
                items
                    .into_iter()
                    .map(|i| i.str().map(str::to_owned))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?;
        d.done()?;
        s.deprecated = Some(Deprecation {
            since,
            note,
            replacement,
        });
    }
    Ok(())
}
