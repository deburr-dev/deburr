//! The span laws (in bounds, nested, disjoint, scalar round trip) and the shape of the tree on
//! hand-written TOML, including the awkward corners. These are syntax-tier tests over the
//! existing kernel `Span` and `LineIndex`; no new kernel claim is made (see docs/spec/kernel.md).

use crate::common::{laws_all, laws_total, text_of};
use deburr_syntax::{Format, Kind, Seg, TableOrigin, parse};

const DOC: &str = r#"# comment
title = "TOML Example"
a.b.c = 1
"quoted key" = 'lit'
'it''s' = 0x_FF_u
[owner]
name = "Tom"
dob = 1979-05-27T07:32:00-08:00
[database]
ports = [ 8000, 8001, [ 1, 2 ], { x = 1 } ]
data = [ ["delta", "phi"], [3.14] ]
inline = { a = 1, b = { c = [true, false] }, "d e" = 9_000 }
[[products]]
name = "Hammer"
[[products]]
name = "Nail"
[products.meta]
sku = 1
[owner.address]
city = "Ünïcode ☃ 😀"
multi = """
two
lines"""
"#;

#[test]
fn laws_on_a_rich_document() {
    // `0x_FF_u` is deliberately invalid; the valid twin is below.
    let (_, errors) = laws_total(DOC);
    assert!(!errors.is_empty());
    let good = DOC.replace("'it''s' = 0x_FF_u\n", "'its' = 0xFF\n");
    let tree = laws_all(&good);
    let at = |p: &[Seg<'_>]| tree.node(tree.get(p).unwrap()).unwrap();
    assert_eq!(
        at(&[Seg::Key("a"), Seg::Key("b"), Seg::Key("c")]).kind,
        Kind::Int(1)
    );
    assert_eq!(at(&[Seg::Key("its")]).kind, Kind::Int(255));
    assert_eq!(at(&[Seg::Key("quoted key")]).kind, Kind::Str("lit".into()));
    assert_eq!(
        at(&[Seg::Key("products"), Seg::Index(1), Seg::Key("name")]).kind,
        Kind::Str("Nail".into())
    );
    assert_eq!(
        at(&[
            Seg::Key("products"),
            Seg::Index(1),
            Seg::Key("meta"),
            Seg::Key("sku")
        ])
        .kind,
        Kind::Int(1)
    );
    let ports = tree
        .get(&[Seg::Key("database"), Seg::Key("ports")])
        .unwrap();
    assert_eq!(tree.children(ports).len(), 4);
    let ports_span = tree.node(ports).unwrap().span;
    let t = text_of(&good, ports_span);
    assert!(t.starts_with("[ 8000") && t.ends_with("} ]"), "{t:?}");
    let last = tree.children(ports).last().unwrap();
    assert_eq!(text_of(&good, tree.node(*last).unwrap().span), "{ x = 1 }");
    // inline-table entries have both ends
    let inline = tree
        .get(&[Seg::Key("database"), Seg::Key("inline")])
        .unwrap();
    assert_eq!(
        text_of(&good, tree.node(inline).unwrap().span),
        r#"{ a = 1, b = { c = [true, false] }, "d e" = 9_000 }"#
    );
    let d_e = tree
        .node(
            tree.get(&[Seg::Key("database"), Seg::Key("inline"), Seg::Key("d e")])
                .unwrap(),
        )
        .unwrap();
    let e = d_e.entry.as_ref().unwrap();
    assert_eq!(text_of(&good, e.key_span), "\"d e\"");
    assert_eq!(text_of(&good, e.whole), "\"d e\" = 9_000");
    assert_eq!(d_e.kind, Kind::Int(9000));
    // arrays of tables
    let products = tree.get(&[Seg::Key("products")]).unwrap();
    assert_eq!(tree.children(products).len(), 2);
    let first = tree.node(tree.children(products)[0]).unwrap();
    let Kind::Table { header, origin, .. } = &first.kind else {
        panic!()
    };
    assert_eq!(*origin, TableOrigin::ArrayHeader);
    assert_eq!(text_of(&good, header.unwrap()), "[[products]]");
    // implicit tables from dotted keys
    let a = tree.node(tree.get(&[Seg::Key("a")]).unwrap()).unwrap();
    assert!(matches!(
        a.kind,
        Kind::Table {
            origin: TableOrigin::Implicit,
            ..
        }
    ));
    assert_eq!(text_of(&good, a.span), "b.c = 1");
    assert_eq!(text_of(&good, a.entry.as_ref().unwrap().whole), "a.b.c = 1");
}

#[test]
fn a_table_defined_in_two_places_keeps_every_law() {
    let text = "[a]\nx = 1\n[b]\ny = 2\n[a.c]\nz = 3\n";
    let tree = laws_all(text);
    // `a` (extent through `[a.c]`) interleaves with `b`: documented, not disjoint by design.
    let a = tree.node(tree.get(&[Seg::Key("a")]).unwrap()).unwrap();
    let b = tree.node(tree.get(&[Seg::Key("b")]).unwrap()).unwrap();
    assert!(!a.span.disjoint(b.span));
    assert_eq!(
        text_of(
            text,
            tree.node(
                tree.get(&[Seg::Key("a"), Seg::Key("c"), Seg::Key("z")])
                    .unwrap()
            )
            .unwrap()
            .span
        ),
        "3"
    );
}

#[test]
fn scalars_of_every_kind() {
    let text = "i = -17\nh = 0xdead_beef\no = 0o17\nb = 0b101\nf = 1e3\nf2 = -inf\nt = true\nd = 07:32:00\nd2 = 1979-05-27\ns = \"a\\tb\\u00e9\"\nl = 'raw\\n'\nm = '''x\ny'''\n";
    let tree = laws_all(text);
    let kind = |k: &str| {
        tree.node(tree.get(&[Seg::Key(k)]).unwrap())
            .unwrap()
            .kind
            .clone()
    };
    assert_eq!(kind("i"), Kind::Int(-17));
    assert_eq!(kind("h"), Kind::Int(0xdead_beef));
    assert_eq!(kind("o"), Kind::Int(15));
    assert_eq!(kind("b"), Kind::Int(5));
    assert_eq!(kind("t"), Kind::Bool(true));
    assert_eq!(kind("s"), Kind::Str("a\tb\u{e9}".into()));
    assert_eq!(kind("l"), Kind::Str("raw\\n".into()));
    assert_eq!(kind("m"), Kind::Str("x\ny".into()));
    assert!(matches!(kind("d"), Kind::DateTime(_)) && matches!(kind("d2"), Kind::DateTime(_)));
    let Kind::Float(f) = kind("f2") else { panic!() };
    assert_eq!(f64::from_bits(f.0), f64::NEG_INFINITY);
}

#[test]
fn crlf_empty_and_comment_only_documents() {
    for text in ["", "\n", "# only\r\n", "a = 1\r\n[t]\r\nb = [1,\r\n 2]\r\n"] {
        laws_all(text);
    }
}

#[test]
fn integer_out_of_i64_is_one_error_with_the_span() {
    let text = "ok = 1\nbig = 9223372036854775808\n";
    let (tree, errors) = laws_total(text);
    assert_eq!(errors.len(), 1);
    assert_eq!(text_of(text, errors[0].span), "9223372036854775808");
    assert_eq!(&*errors[0].message, "integer does not fit in 64 bits");
    let big = tree.node(tree.get(&[Seg::Key("big")]).unwrap()).unwrap();
    assert_eq!(big.kind, Kind::Int(9_223_372_036_854_775_808));
}

#[test]
fn duplicate_keys_use_toml_segment_identity() {
    // Quoting a segment preserves its identity; quoting the whole dotted name does not.
    let (_, errors) = laws_total("a.b = 1\na.\"b\" = 2\n");
    assert!(errors.iter().any(|e| e.code == "DBR-S001"));
    let tree = laws_all("a.b = 1\n\"a.b\" = 2\n");
    assert_ne!(
        tree.get(&[Seg::Key("a"), Seg::Key("b")]).unwrap(),
        tree.get(&[Seg::Key("a.b")]).unwrap()
    );
}

#[test]
fn malformed_inputs_recover_with_errors_as_data() {
    let cases: &[(&str, &str)] = &[
        ("[editor\nscrolloff = 5\n", "unclosed table"),
        ("a = \n", "missing value"),
        ("a = 1\na = 2\n", "duplicate key"),
        ("a = [1, 2\nb = 3\n", "unclosed array"),
        ("a = { b = 1, \n", "unclosed inline table"),
        ("a = \"unterminated\nb = 1\n", "unterminated string"),
        ("= 1\n", "no key"),
        ("a b = 1\n", "two keys"),
        ("[a]\n[a]\n", "duplicate table"),
        ("a = 1__2\n", "bad int"),
        ("a = 1979-13-45\n", "bad date"),
        ("a = 'ü\n", "multibyte then eof"),
        ("[[a]]\n[a]\n", "table vs array of tables"),
    ];
    for (text, why) in cases {
        let (tree, errors) = laws_total(text);
        assert!(!errors.is_empty(), "{why}: expected an error for {text:?}");
        assert!(tree.node(tree.root).is_some(), "{why}: tree always exists");
    }
    // The valid part before the error survives (recovery).
    let (tree, errors) = laws_total("good = 1\nbad = = 2\nalso = 3\n");
    assert!(!errors.is_empty());
    assert!(tree.get(&[Seg::Key("good")]).is_some());
}

#[test]
fn errors_carry_a_byte_span_the_line_index_can_place() {
    let text = "a = 1\nb = \n";
    let (_, errors) = parse(Format::Toml, text);
    let e = errors.first().unwrap();
    let index = deburr_kernel::position::LineIndex::new(text.as_bytes()).unwrap();
    let p = index.locate(
        text.as_bytes(),
        e.span.start(),
        deburr_kernel::position::ColumnUnit::Scalars,
    );
    assert_eq!(p.line, 1);
}
