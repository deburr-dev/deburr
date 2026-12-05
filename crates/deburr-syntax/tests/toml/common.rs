//! Shared helpers: the span laws, a corpus loader and a tiny deterministic PRNG.

use deburr_kernel::position::{ColumnUnit, LineIndex};
use deburr_kernel::span::Span;
use deburr_syntax::{Format, Kind, NodeId, SyntaxError, TableOrigin, Tree, parse};

pub fn text_of(text: &str, span: Span) -> &str {
    text.get(span.start() as usize..span.end() as usize)
        .unwrap_or_else(|| panic!("span {span:?} not on char boundaries of {text:?}"))
}

pub fn is_scalar(kind: &Kind) -> bool {
    !matches!(kind, Kind::Array(_) | Kind::Table { .. })
}

/// Law 1, in bounds: every span (nodes, keys, wholes, headers, errors) lies inside the text on
/// char boundaries; the root covers the whole text.
pub fn law_in_bounds(text: &str, tree: &Tree, errors: &[SyntaxError]) {
    let doc = Span::new(0, text.len() as u32).unwrap();
    let check = |s: Span| {
        assert!(doc.contains(s), "span {s:?} outside 0..{}", text.len());
        assert!(
            text.is_char_boundary(s.start() as usize) && text.is_char_boundary(s.end() as usize),
            "span {s:?} splits a char"
        );
    };
    for node in tree.nodes() {
        check(node.span);
        if let Some(e) = &node.entry {
            check(e.key_span);
            check(e.whole);
        }
        if let Kind::Table {
            header: Some(h), ..
        } = &node.kind
        {
            check(*h);
        }
    }
    for e in errors {
        check(e.span);
        assert_eq!(e.code, "DBR-S001");
    }
    let root = tree.node(tree.root).expect("root exists");
    assert_eq!(root.span, doc, "root covers the text");
    assert!(root.entry.is_none());
}

/// Law 2, nested: key and value lie in the entry's `whole`; a container's span contains each
/// child's `whole` (member span for array members); a header lies in its table's span.
pub fn law_nested(tree: &Tree) {
    for node in tree.nodes() {
        if let Some(e) = &node.entry {
            assert!(e.whole.contains(e.key_span));
            assert!(e.whole.contains(node.span));
        }
        if let Kind::Table {
            header: Some(h), ..
        } = &node.kind
        {
            assert!(node.span.contains(*h));
        }
    }
    fn walk(tree: &Tree, id: NodeId) {
        let node = tree.node(id).unwrap();
        for child in tree.children(id) {
            let c = tree.node(*child).unwrap();
            let outer = c.entry.as_ref().map_or(c.span, |e| e.whole);
            assert!(
                node.span.contains(outer),
                "{:?} not in {:?}",
                outer,
                node.span
            );
            walk(tree, *child);
        }
    }
    walk(tree, tree.root);
}

fn pairwise_disjoint(spans: &[Span], what: &str) {
    for (i, a) in spans.iter().enumerate() {
        for b in spans.iter().skip(i + 1) {
            assert!(a.disjoint(*b), "{what}: {a:?} overlaps {b:?}");
        }
    }
}

/// Law 3, disjoint. (a) Every key span and every scalar span in the tree are pairwise disjoint.
/// (b) Section headers are pairwise disjoint. (c) The members of an array and the entries of an
/// inline table are pairwise disjoint (sections are not compared: a table defined in several
/// places has an extent that interleaves with its siblings').
pub fn law_disjoint(tree: &Tree) {
    let mut leaves = Vec::new();
    let mut headers = Vec::new();
    for (index, node) in tree.nodes().iter().enumerate() {
        if let Some(e) = &node.entry {
            leaves.push(e.key_span);
        }
        if is_scalar(&node.kind) {
            leaves.push(node.span);
        }
        if let Kind::Table {
            header,
            origin,
            entries,
        } = &node.kind
        {
            if let Some(h) = header {
                headers.push(*h);
            }
            if *origin == TableOrigin::Inline {
                let spans: Vec<Span> = entries
                    .iter()
                    .map(|id| tree.node(*id).unwrap().entry.as_ref().unwrap().whole)
                    .collect();
                pairwise_disjoint(&spans, "inline table entries");
            }
        }
        if let Kind::Array(items) = &node.kind {
            let spans: Vec<Span> = items
                .iter()
                .map(|id| tree.node(*id).unwrap().span)
                .collect();
            let header_array = items.iter().any(|id| {
                matches!(
                    tree.node(*id).unwrap().kind,
                    Kind::Table {
                        origin: TableOrigin::ArrayHeader,
                        ..
                    }
                )
            });
            if !header_array {
                pairwise_disjoint(&spans, "array members");
            }
        }
        let _ = index;
    }
    pairwise_disjoint(&leaves, "keys and scalars");
    pairwise_disjoint(&headers, "headers");
}

/// Law 4, scalar round trip: parsing `source[span]` alone gives the same value, and parsing a
/// key's text alone gives the same key.
pub fn law_round_trip(text: &str, tree: &Tree) {
    for node in tree.nodes() {
        if let Some(e) = &node.entry {
            let slice = text_of(text, e.key_span);
            let doc = format!("{slice} = 0\n");
            let (t, errs) = parse(Format::Toml, &doc);
            assert!(errs.is_empty(), "key {slice:?} did not re-parse: {errs:?}");
            let root = t.node(t.root).unwrap();
            let Kind::Table { entries, .. } = &root.kind else {
                panic!()
            };
            let first = t.node(entries[0]).unwrap().entry.as_ref().unwrap();
            assert_eq!(first.key, e.key, "key round trip of {slice:?}");
        }
        if is_scalar(&node.kind) {
            let slice = text_of(text, node.span);
            let doc = format!("v = {slice}\n");
            let (t, errs) = parse(Format::Toml, &doc);
            // An out-of-range integer is an error by design; its saturated value still agrees.
            assert!(
                errs.iter()
                    .all(|e| &*e.message == "integer does not fit in 64 bits"),
                "scalar {slice:?} did not re-parse: {errs:?}"
            );
            let v = t.get(&[deburr_syntax::Seg::Key("v")]).unwrap();
            assert_eq!(
                t.node(v).unwrap().kind,
                node.kind,
                "round trip of {slice:?}"
            );
        }
    }
}

/// Spans feed the kernel `LineIndex`: located line and column agree with a direct count.
pub fn law_line_index(text: &str, tree: &Tree, errors: &[SyntaxError]) {
    let index = LineIndex::new(text.as_bytes()).unwrap();
    let mut offsets: Vec<u32> = Vec::new();
    for node in tree.nodes() {
        offsets.push(node.span.start());
        offsets.push(node.span.end());
        if let Some(e) = &node.entry {
            offsets.push(e.key_span.start());
        }
    }
    offsets.extend(errors.iter().map(|e| e.span.start()));
    for off in offsets {
        let before = &text[..off as usize];
        let line = before.matches('\n').count() as u32;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let scalars = before[line_start..].chars().count() as u32;
        let utf16 = before[line_start..].encode_utf16().count() as u32;
        let bytes = (before.len() - line_start) as u32;
        for (unit, col) in [
            (ColumnUnit::Scalars, scalars),
            (ColumnUnit::Utf16, utf16),
            (ColumnUnit::Bytes, bytes),
        ] {
            let p = index.locate(text.as_bytes(), off, unit);
            assert_eq!((p.line, p.column), (line, col), "offset {off} {unit:?}");
        }
    }
}

/// All laws that hold for every input, including broken ones (recovery is best effort).
pub fn laws_total(text: &str) -> (Tree, Vec<SyntaxError>) {
    let (tree, errors) = parse(Format::Toml, text);
    law_in_bounds(text, &tree, &errors);
    law_nested(&tree);
    law_line_index(text, &tree, &errors);
    (tree, errors)
}

/// Every law, for input that parses without error.
pub fn laws_all(text: &str) -> Tree {
    let (tree, errors) = laws_total(text);
    assert!(
        errors.is_empty(),
        "unexpected errors {errors:?} in {text:?}"
    );
    law_disjoint(&tree);
    law_round_trip(text, &tree);
    tree
}

/// xorshift64*: deterministic, dependency-free.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

pub fn corpus(dir: &str) -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(dir);
    let mut out: Vec<(String, String)> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{root:?}: {e}"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}
