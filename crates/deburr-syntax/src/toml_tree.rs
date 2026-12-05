//! TOML to the common tree, over `toml::de::DeTable::parse_recoverable` (spans on every key and
//! value, no serde). The crate's own spans for tables are the header text or just the key, so
//! table spans are rebuilt here as the hull of the header and the entries.

use core::ops::Range;

use deburr_kernel::span::Span;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::tree::{
    Entry, FloatBits, Format, KeyText, Kind, Node, NodeId, SYNTAX_CODE, SyntaxError, TableOrigin,
    Tree,
};

pub(crate) fn parse(text: &str) -> (Tree, Vec<SyntaxError>) {
    let degenerate = |errors: Vec<SyntaxError>| {
        (
            Tree::from_parts(NodeId::new(0), Vec::new(), Format::Toml),
            errors,
        )
    };
    let Some(zero) = Span::new(0, 0) else {
        return degenerate(Vec::new());
    };
    let Some(doc) = u32::try_from(text.len())
        .ok()
        .and_then(|len| Span::new(0, len))
    else {
        // Over 4 GiB (refused at the edge): a tree with no nodes and the one error.
        return degenerate(vec![SyntaxError {
            code: SYNTAX_CODE,
            message: "document is larger than 4 GiB".into(),
            span: zero,
        }]);
    };
    let (table, errors) = DeTable::parse_recoverable(text);
    let mut b = Builder {
        text,
        doc,
        nodes: Vec::new(),
        errors: Vec::new(),
    };
    let root = b.table(table.get_ref(), None, TableOrigin::Root, None, doc);
    let mut all: Vec<SyntaxError> = errors
        .iter()
        .map(|e| SyntaxError {
            code: SYNTAX_CODE,
            message: e.message().into(),
            span: match e.span() {
                Some(range) => b.span(&range),
                None => b.end(),
            },
        })
        .collect();
    all.append(&mut b.errors);
    all.sort_by_key(|e| (e.span.start(), e.span.end()));
    (Tree::from_parts(root, b.nodes, Format::Toml), all)
}

struct Builder<'t> {
    text: &'t str,
    doc: Span,
    nodes: Vec<Node>,
    errors: Vec<SyntaxError>,
}

impl Builder<'_> {
    /// `range` clamped into the text, on char boundaries, `start <= end`.
    fn span(&self, range: &Range<usize>) -> Span {
        let len = usize::try_from(self.doc.end()).unwrap_or(usize::MAX);
        let mut start = range.start.min(len);
        let mut end = range.end.min(len).max(start);
        while start > 0 && !self.text.is_char_boundary(start) {
            start = start.saturating_sub(1);
        }
        while end < len && !self.text.is_char_boundary(end) {
            end = end.saturating_add(1);
        }
        let start = u32::try_from(start).unwrap_or(self.doc.end());
        let end = u32::try_from(end).unwrap_or(self.doc.end());
        Span::new(start, end).unwrap_or(self.doc)
    }

    fn end(&self) -> Span {
        Span::new(self.doc.end(), self.doc.end()).unwrap_or(self.doc)
    }

    fn push(&mut self, node: Node) -> NodeId {
        let id = NodeId::new(u32::try_from(self.nodes.len()).unwrap_or(u32::MAX));
        self.nodes.push(node);
        id
    }

    fn span_of(&self, id: NodeId) -> Option<Span> {
        self.nodes
            .get(usize::try_from(id.index()).ok()?)
            .map(|n| n.span)
    }

    fn whole_of(&self, id: NodeId) -> Option<Span> {
        self.nodes
            .get(usize::try_from(id.index()).ok()?)
            .map(|n| n.entry.as_ref().map_or(n.span, |e| e.whole))
    }

    /// The first bytes of the text at `span`.
    fn starts_with(&self, span: Span, prefix: &str) -> bool {
        let from = usize::try_from(span.start()).unwrap_or(usize::MAX);
        self.text
            .get(from..)
            .is_some_and(|rest| rest.starts_with(prefix))
    }

    fn value(&mut self, value: &Spanned<DeValue<'_>>, key: Option<(KeyText, Span)>) -> NodeId {
        let span = self.span(&value.span());
        match value.get_ref() {
            DeValue::Table(table) => {
                let origin = if self.starts_with(span, "{") {
                    TableOrigin::Inline
                } else if self.starts_with(span, "[[") {
                    TableOrigin::ArrayHeader
                } else if self.starts_with(span, "[") {
                    TableOrigin::Header
                } else {
                    TableOrigin::Implicit
                };
                self.table(table, key, origin, Some(span), span)
            }
            DeValue::Array(items) => {
                let members: Vec<NodeId> =
                    items.iter().map(|item| self.value(item, None)).collect();
                // `[[a]]` array: the crate gives the array the span of its first header.
                let header_array = items.iter().next().is_some_and(|first| {
                    matches!(first.get_ref(), DeValue::Table(_))
                        && self.span(&first.span()) == span
                        && self.starts_with(span, "[[")
                });
                let span = members
                    .iter()
                    .filter_map(|id| self.span_of(*id))
                    .fold(if header_array { None } else { Some(span) }, |acc, s| {
                        Some(acc.map_or(s, |a| a.hull(s)))
                    })
                    .unwrap_or(span);
                self.finish(Kind::Array(members), span, key)
            }
            DeValue::String(s) => self.finish(Kind::Str(s.as_ref().into()), span, key),
            DeValue::Boolean(b) => self.finish(Kind::Bool(*b), span, key),
            DeValue::Datetime(d) => {
                self.finish(Kind::DateTime(d.to_string().into_boxed_str()), span, key)
            }
            DeValue::Float(f) => {
                let bits = f.as_str().parse::<f64>().map_or(0, f64::to_bits);
                self.finish(Kind::Float(FloatBits(bits)), span, key)
            }
            DeValue::Integer(n) => {
                let (int, fits) = match i128::from_str_radix(n.as_str(), n.radix()) {
                    Ok(v) => (v, i64::try_from(v).is_ok()),
                    Err(_) => (
                        if n.as_str().starts_with('-') {
                            i128::MIN
                        } else {
                            i128::MAX
                        },
                        false,
                    ),
                };
                if !fits {
                    self.errors.push(SyntaxError {
                        code: SYNTAX_CODE,
                        message: "integer does not fit in 64 bits".into(),
                        span,
                    });
                }
                self.finish(Kind::Int(int), span, key)
            }
        }
    }

    fn finish(&mut self, kind: Kind, span: Span, key: Option<(KeyText, Span)>) -> NodeId {
        let entry = key.map(|(key, key_span)| Entry {
            key,
            key_span,
            whole: key_span.hull(span),
        });
        self.push(Node { kind, span, entry })
    }

    /// A table node. `header` is the crate's span for a section or inline table; `span` the
    /// starting extent (the header, the braces, or the key for an implicit table).
    fn table(
        &mut self,
        table: &DeTable<'_>,
        key: Option<(KeyText, Span)>,
        origin: TableOrigin,
        header: Option<Span>,
        span: Span,
    ) -> NodeId {
        let mut rows: Vec<(Span, &str, &Spanned<DeValue<'_>>)> = table
            .iter()
            .map(|(k, v)| (self.span(&k.span()), k.get_ref().as_ref(), v))
            .collect();
        rows.sort_by_key(|(key_span, _, _)| (key_span.start(), key_span.end()));
        let mut entries = Vec::with_capacity(rows.len());
        for (key_span, name, value) in rows {
            entries.push(self.value(value, Some((KeyText::new(name), key_span))));
        }
        let own = match origin {
            TableOrigin::Root => Some(self.doc),
            TableOrigin::Header | TableOrigin::ArrayHeader | TableOrigin::Inline => Some(span),
            TableOrigin::Implicit => None,
        };
        let extent = entries
            .iter()
            .filter_map(|id| self.whole_of(*id))
            .fold(own, |acc, s| Some(acc.map_or(s, |a| a.hull(s))))
            .unwrap_or(span);
        let header = match origin {
            TableOrigin::Header | TableOrigin::ArrayHeader => header,
            TableOrigin::Root | TableOrigin::Inline | TableOrigin::Implicit => None,
        };
        self.finish(
            Kind::Table {
                entries,
                header,
                origin,
            },
            extent,
            key,
        )
    }
}
