use std::collections::BTreeMap;

use deburr_kernel::{span::Span, suggest::suggest, version::Version};
use deburr_model::{
    Literal, Schema, SchemaKind as S,
    report::{Code, Edit, Fix},
};
use deburr_syntax::{Entry, Kind, Node, NodeId, TableOrigin, Tree};

pub(crate) struct Finding {
    pub code: Code,
    pub span: Option<Span>,
    pub message: String,
    pub note: Option<String>,
    pub help: Option<String>,
    pub fix: Option<Fix>,
}

impl Finding {
    #[tauten::effects()]
    pub(crate) fn new(code: Code, span: Option<Span>, message: impl Into<String>) -> Self {
        Self {
            code,
            span,
            message: message.into(),
            note: None,
            help: None,
            fix: None,
        }
    }
    fn rename(&mut self, span: Span, replacement: &str) {
        self.fix = Some(Fix {
            applicability: "maybe-incorrect",
            edits: vec![Edit {
                start: span.start(),
                end: span.end(),
                text: key_text(replacement),
            }],
        });
    }
}

/// Encode one literal TOML key segment, not a dotted path or untrusted TOML fragment.
fn key_text(key: &str) -> String {
    if !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return key.to_owned();
    }
    let mut out = String::from("\"");
    for ch in key.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '\x00'..='\x1f' | '\x7f' => {
                out.push_str("\\u00");
                out.extend(char::from_digit(u32::from(ch) >> 4, 16));
                out.extend(char::from_digit(u32::from(ch) & 15, 16));
            }
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn kind_name(kind: &S) -> &'static str {
    match kind {
        S::Bool => "a boolean",
        S::Int { .. } => "an integer",
        S::Float => "a float",
        S::String => "a string",
        S::Datetime => "a date or time",
        S::Null => "null",
        S::Table { .. } => "a table",
        S::Item(_) => "an array",
        S::Enum(items) => match items.first() {
            Some(Literal::String(_)) => "a string",
            Some(Literal::Int(_)) => "an integer",
            Some(Literal::Bool(_)) => "a boolean",
            None => "an enum literal",
        },
        S::Any(_) => "one of the declared types",
        S::Free => "any value",
    }
}

fn outer(schema: &S, kind: &Kind) -> bool {
    match schema {
        S::Free => true,
        S::Bool => matches!(kind, Kind::Bool(_)),
        S::Int { .. } => matches!(kind, Kind::Int(_)),
        S::Float => matches!(kind, Kind::Float(_)),
        S::String => matches!(kind, Kind::Str(_)),
        S::Datetime => matches!(kind, Kind::DateTime(_)),
        S::Null => matches!(kind, Kind::Null),
        S::Table { .. } => matches!(kind, Kind::Table { .. }),
        S::Item(_) => matches!(kind, Kind::Array(_)),
        S::Enum(items) => matches!(
            (items.first(), kind),
            (Some(Literal::String(_)), Kind::Str(_))
                | (Some(Literal::Int(_)), Kind::Int(_))
                | (Some(Literal::Bool(_)), Kind::Bool(_))
        ),
        S::Any(alts) => alts.iter().any(|s| outer(&s.kind, kind)),
    }
}

fn constrained(schema: &S, kind: &Kind) -> bool {
    match (schema, kind) {
        (S::Enum(items), kind) => items.iter().any(|lit| match (lit, kind) {
            (Literal::String(x), Kind::Str(y)) => x.as_str() == y.as_ref(),
            (Literal::Bool(x), Kind::Bool(y)) => x == y,
            (Literal::Int(x), Kind::Int(y)) => i128::from(*x) == *y,
            _ => false,
        }),
        (S::Int { min, max }, Kind::Int(x)) => {
            min.is_none_or(|n| i128::from(n) <= *x) && max.is_none_or(|n| *x <= i128::from(n))
        }
        _ => true,
    }
}

fn has_secret(schema: &Schema) -> bool {
    schema.secret
        || match &schema.kind {
            S::Table { keys, each } => {
                each.as_deref().is_some_and(has_secret) || keys.values().any(has_secret)
            }
            S::Item(item) => has_secret(item),
            // Format 1 forbids annotations anywhere inside alternatives.
            S::Any(_)
            | S::Enum(_)
            | S::Bool
            | S::Int { .. }
            | S::Float
            | S::String
            | S::Datetime
            | S::Null
            | S::Free => false,
        }
}

fn version_text(v: &Version) -> String {
    v.components()
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

pub(crate) struct Walk<'a> {
    tree: &'a Tree,
    version: &'a Version,
    fixes: bool,
    path: Vec<&'a str>,
    pub finds: Vec<Finding>,
    pub protected: Vec<Span>,
}

const INVALID_TREE: &str = "DBR-I001: inconsistent syntax tree";

impl<'a> Walk<'a> {
    #[tauten::effects(fail)]
    pub(crate) fn run(
        tree: &'a Tree,
        schema: &Schema,
        version: &'a Version,
        fixes: bool,
    ) -> Result<Self, String> {
        let mut state = Self {
            tree,
            version,
            fixes,
            path: Vec::new(),
            finds: Vec::new(),
            protected: Vec::new(),
        };
        state.visit(tree.root, schema, false, false, &[])?;
        Ok(state)
    }

    fn value_span(&self, node: &Node) -> Span {
        match &node.kind {
            Kind::Table {
                header: Some(span), ..
            } => *span,
            Kind::Table {
                origin: TableOrigin::Implicit,
                ..
            } => node
                .entry
                .as_ref()
                .map_or(node.span, |entry| entry.key_span),
            Kind::Array(items) => match items
                .first()
                .and_then(|id| self.tree.node(*id))
                .map(|n| &n.kind)
            {
                Some(Kind::Table {
                    origin: TableOrigin::ArrayHeader,
                    header: Some(span),
                    ..
                }) => *span,
                _ => node.span,
            },
            Kind::Bool(_)
            | Kind::Int(_)
            | Kind::Float(_)
            | Kind::Str(_)
            | Kind::DateTime(_)
            | Kind::Null
            | Kind::Table { .. } => node.span,
        }
    }

    fn protect(&mut self, node: &Node) {
        self.protected
            .push(node.entry.as_ref().map_or(node.span, |entry| entry.whole));
    }

    /// `trial` is a pure acceptance query on an annotation-free union alternative. It
    /// must not emit findings, produce fixes, or choose a branch based on its order.
    fn visit(
        &mut self,
        id: NodeId,
        schema: &Schema,
        inherited_secret: bool,
        trial: bool,
        siblings: &[NodeId],
    ) -> Result<bool, String> {
        let node = self.tree.node(id).ok_or(INVALID_TREE)?;
        if schema.secret && !inherited_secret {
            self.protect(node);
        }
        let secret = inherited_secret || schema.secret;
        if matches!(schema.kind, S::Free) {
            return Ok(true);
        }
        if !trial
            && let Some(entry) = &node.entry
            && self.lifecycle(schema, entry, node, siblings, inherited_secret)
        {
            if !secret && has_secret(schema) {
                self.protect(node);
            }
            return Ok(false);
        }
        if !outer(&schema.kind, &node.kind) {
            if !trial {
                if !secret && has_secret(schema) {
                    self.protect(node);
                }
                self.finds.push(Finding::new(
                    Code::T001,
                    Some(self.value_span(node)),
                    format!("expected {}", kind_name(&schema.kind)),
                ));
            }
            return Ok(false);
        }
        match (&schema.kind, &node.kind) {
            (S::Table { keys, each }, Kind::Table { entries, .. }) => {
                let mut valid = true;
                for &id in entries {
                    let child = self.tree.node(id).ok_or(INVALID_TREE)?;
                    let entry = child.entry.as_ref().ok_or(INVALID_TREE)?;
                    let key = entry.key.as_str();
                    if let Some(field) = keys.get(key).or(each.as_deref()) {
                        self.path.push(key);
                        valid &= self.visit(id, field, secret, trial, entries)?;
                        self.path.pop();
                    } else {
                        valid = false;
                        if !trial {
                            self.unknown(child, entry, entries, keys, secret);
                        }
                    }
                    if trial && !valid {
                        break;
                    }
                }
                return Ok(valid);
            }
            (S::Item(item), Kind::Array(items)) => {
                let mut valid = true;
                for &id in items {
                    valid &= self.visit(id, item, secret, trial, &[])?;
                    if trial && !valid {
                        break;
                    }
                }
                return Ok(valid);
            }
            (S::Any(alts), _) => {
                for alt in alts {
                    if self.visit(id, alt, secret, true, siblings)? {
                        return Ok(true);
                    }
                }
            }
            _ if constrained(&schema.kind, &node.kind) => return Ok(true),
            _ => {}
        }
        if !trial {
            let message = match &schema.kind {
                S::Int {
                    min: Some(n),
                    max: Some(m),
                } => format!("expected an integer from {n} through {m}"),
                S::Int { min: Some(n), .. } => format!("expected an integer of at least {n}"),
                S::Int { max: Some(n), .. } => format!("expected an integer of at most {n}"),
                S::Enum(_) => "value is not in the allowed set".to_owned(),
                S::Any(_) => "value does not satisfy any declared alternative".to_owned(),
                S::Int {
                    min: None,
                    max: None,
                }
                | S::Bool
                | S::Float
                | S::String
                | S::Datetime
                | S::Null
                | S::Table { .. }
                | S::Free
                | S::Item(_) => return Err(INVALID_TREE.to_owned()),
            };
            self.finds
                .push(Finding::new(Code::T002, Some(node.span), message));
        }
        Ok(false)
    }

    fn lifecycle(
        &mut self,
        schema: &Schema,
        entry: &Entry,
        node: &Node,
        siblings: &[NodeId],
        hidden: bool,
    ) -> bool {
        let key = || {
            if hidden {
                "protected key".to_owned()
            } else {
                format!("`{}`", entry.key.as_str())
            }
        };
        let at = Some(entry.key_span);
        if let Some(v) = &schema.since
            && self.version.since_unmet(v)
        {
            self.finds.push(Finding::new(
                Code::D002,
                at,
                format!("{} needs version {} or newer", key(), version_text(v)),
            ));
            return true;
        }
        if let Some(v) = &schema.removed
            && self.version.removed_by(v)
        {
            self.finds.push(Finding::new(
                Code::D003,
                at,
                format!("{} was removed in version {}", key(), version_text(v)),
            ));
            return true;
        }
        if let Some(dep) = &schema.deprecated
            && dep.since.le(self.version)
        {
            let mut finding = Finding::new(
                Code::D001,
                at,
                format!("{} is deprecated since {}", key(), version_text(&dep.since)),
            );
            finding.note.clone_from(&dep.note);
            if !hidden
                && let Some(path) = &dep.replacement
                && let Some((last, prefix)) = path.split_last()
            {
                let full = path
                    .iter()
                    .map(|s| key_text(s))
                    .collect::<Vec<_>>()
                    .join(".");
                finding.help = Some(format!("use `{full}` instead"));
                // A leaf rename in the same table preserves the original TOML shape.
                if self.fixes
                    && self.path.split_last().is_some_and(|(_, parent)| {
                        parent.iter().copied().eq(prefix.iter().map(String::as_str))
                    })
                    && !self.section(node)
                    && !self.occupied(siblings, last)
                {
                    finding.rename(entry.key_span, last);
                }
            }
            self.finds.push(finding);
        }
        false
    }

    fn occupied(&self, siblings: &[NodeId], target: &str) -> bool {
        siblings.iter().any(|id| {
            self.tree
                .node(*id)
                .and_then(|node| node.entry.as_ref())
                .is_some_and(|entry| entry.key.as_str() == target)
        })
    }

    fn section(&self, node: &Node) -> bool {
        match &node.kind {
            Kind::Table { origin, .. } => *origin != TableOrigin::Inline,
            Kind::Array(items) => items
                .first()
                .and_then(|id| self.tree.node(*id))
                .is_some_and(|n| {
                    matches!(
                        n.kind,
                        Kind::Table {
                            origin: TableOrigin::ArrayHeader,
                            ..
                        }
                    )
                }),
            Kind::Bool(_)
            | Kind::Int(_)
            | Kind::Float(_)
            | Kind::Str(_)
            | Kind::DateTime(_)
            | Kind::Null => false,
        }
    }

    fn unknown(
        &mut self,
        node: &Node,
        entry: &Entry,
        siblings: &[NodeId],
        keys: &BTreeMap<String, Schema>,
        hidden: bool,
    ) {
        let section = self.section(node);
        let (code, what) = if section {
            (Code::K002, "section")
        } else {
            (Code::K001, "key")
        };
        let mut message = format!("unknown {what}");
        if !hidden {
            message.push_str(&format!(" `{}`", entry.key.as_str()));
            if !self.path.is_empty() {
                message.push_str(&format!(
                    " in [{}]",
                    self.path
                        .iter()
                        .map(|s| key_text(s))
                        .collect::<Vec<_>>()
                        .join(".")
                ));
            }
        }
        let mut finding = Finding::new(code, Some(entry.key_span), message);
        if !hidden {
            let candidates: Vec<_> = keys
                .iter()
                .filter(|(_, s)| {
                    !s.since
                        .as_ref()
                        .is_some_and(|v| self.version.since_unmet(v))
                        && !s
                            .removed
                            .as_ref()
                            .is_some_and(|v| self.version.removed_by(v))
                })
                .map(|(key, _)| key.as_str())
                .collect();
            if let Some(replacement) = suggest(entry.key.as_str(), &candidates, 2) {
                finding.help = Some(format!("did you mean `{replacement}`?"));
                // One header spelling may have many occurrences; changing only the
                // first would split a section. Nor should a fix create a duplicate.
                if self.fixes && !section && !self.occupied(siblings, replacement) {
                    finding.rename(entry.key_span, replacement);
                }
                if keys.get(replacement).is_some_and(|s| s.secret) {
                    self.protect(node);
                }
            }
        }
        self.finds.push(finding);
    }
}
