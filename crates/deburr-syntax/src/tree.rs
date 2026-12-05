//! The common tree. Spec: `docs/design/02-architecture.md` §4.2.

use deburr_kernel::span::Span;

/// The stable code of every syntax error (`DBR-S001`). Duplicate-key and encoding codes
/// (`DBR-S002`, `DBR-S003`) are not produced here: the `toml` crate reports a duplicate key as a
/// parse error, so it arrives as `DBR-S001`.
pub const SYNTAX_CODE: &str = "DBR-S001";

/// The source format of a [`Tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// TOML 1.x (the `toml` crate's spanned parser).
    Toml,
}

/// Index of a node in its [`Tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    pub(crate) const fn new(index: u32) -> Self {
        Self(index)
    }

    /// The index as stored.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }
}

/// A key's text after unquoting and unescaping.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyText(Box<str>);

impl KeyText {
    pub(crate) fn new(text: &str) -> Self {
        Self(text.into())
    }

    /// The key.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The IEEE-754 bits of a float, so `Kind` stays `Eq`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloatBits(pub u64);

/// Where a table came from in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOrigin {
    /// The document itself.
    Root,
    /// `[a.b]`.
    Header,
    /// One `[[a]]` item.
    ArrayHeader,
    /// `{ a = 1 }`.
    Inline,
    /// Created by a dotted key or by the path of a header (`a` in `a.b = 1` and in `[a.b]`).
    Implicit,
}

/// What a node holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// `true` / `false`.
    Bool(bool),
    /// An integer (saturated to the `i128` range; a value outside `i64` is also a syntax error).
    Int(i128),
    /// A float.
    Float(FloatBits),
    /// A string, unescaped.
    Str(Box<str>),
    /// A date or time, as the `toml` crate prints it.
    DateTime(Box<str>),
    /// No value (unused by TOML).
    Null,
    /// Members in source order.
    Array(Vec<NodeId>),
    /// Entries (nodes whose `entry` is `Some`) in source order.
    Table {
        /// The entries.
        entries: Vec<NodeId>,
        /// The `[a.b]` / `[[a]]` text when the table has one.
        header: Option<Span>,
        /// Where the table came from.
        origin: TableOrigin,
    },
}

/// The key side of a table entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The key.
    pub key: KeyText,
    /// The key as written, quotes included.
    pub key_span: Span,
    /// `key = value`: the hull of the key and the value's span (trivia is not included).
    pub whole: Span,
}

/// A node: a value with its span, and its key when it is a table entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// What it holds.
    pub kind: Kind,
    /// The value as written. For an array or inline table, `[`..`]` or `{`..`}`. For a section
    /// table, the hull of its header and all its entries, which can interleave with a sibling
    /// section when a table is defined in several places.
    pub span: Span,
    /// `Some` when the node is a table entry.
    pub entry: Option<Entry>,
}

/// One step of a path into a tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seg<'a> {
    /// A table key.
    Key(&'a str),
    /// An array index.
    Index(u32),
}

/// A syntax error as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    /// Always [`SYNTAX_CODE`].
    pub code: &'static str,
    /// The parser's message.
    pub message: Box<str>,
    /// Where; empty at the end of the text when the parser gave no location.
    pub span: Span,
}

/// A parsed document: nodes in an arena, the root last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    /// The root table.
    pub root: NodeId,
    nodes: Vec<Node>,
    /// The format parsed.
    pub format: Format,
}

impl Tree {
    pub(crate) fn from_parts(root: NodeId, nodes: Vec<Node>, format: Format) -> Self {
        Self {
            root,
            nodes,
            format,
        }
    }

    /// The node of `id`.
    #[must_use]
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(usize::try_from(id.0).ok()?)
    }

    /// Every node in the arena (children before parents).
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Children of a node: array members or table entries, in source order.
    #[must_use]
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        match self.node(id).map(|n| &n.kind) {
            Some(Kind::Array(items)) => items,
            Some(Kind::Table { entries, .. }) => entries,
            _ => &[],
        }
    }

    /// The node at `path` from the root. For a table, the last entry of a key wins; arrays of
    /// tables are indexed by position.
    #[must_use]
    pub fn get(&self, path: &[Seg<'_>]) -> Option<NodeId> {
        let mut at = self.root;
        for seg in path {
            at = match (seg, self.node(at).map(|n| &n.kind)?) {
                (Seg::Key(key), Kind::Table { entries, .. }) => entries
                    .iter()
                    .rev()
                    .copied()
                    .find(|id| self.key_of(*id) == Some(*key))?,
                (Seg::Index(i), Kind::Array(items)) => {
                    items.get(usize::try_from(*i).ok()?).copied()?
                }
                _ => return None,
            };
        }
        Some(at)
    }

    fn key_of(&self, id: NodeId) -> Option<&str> {
        self.node(id)?.entry.as_ref().map(|e| e.key.as_str())
    }
}
