use deburr_kernel::version::Version;
use deburr_model::{CompiledPack, Literal, SchemaKind, compile, load_embedded};
use std::sync::LazyLock;

// Independently specified preimage and digest in the accepted format-1 RFC.
const SOURCE: &str = r#"pack = 1
id = "demo"
revision = 1
engine_min = "0.1.0"

[tool]
upstream = "example:demo"
versioning = "numeric"
on-unknown = "warns"

[coverage]
verified = ["1.0", "v1"]
evidence = "reviewed"

[source.s]
kind = "docs"
rev = "v1"
watch = ["config.md"]

[file.config]
format = "toml"
match = ["{config}/demo.toml"]

[file.config.root]
src = "s:config.md"
key.rulers = "[int]"
"#;
const GOLDEN:&[u8]=br#"{"coverage":{"evidence":"reviewed","verified":["1","1"]},"engine_min":"0.1","file":{"config":{"format":"toml","match":["{config}/demo.toml"],"root":{"key":{"rulers":{"item":{"type":"int"}}},"src":"s:config.md","type":"table"}}},"id":"demo","pack":1,"revision":1,"source":{"s":{"kind":"docs","rev":"v1","watch":["config.md"]}},"tool":{"on-unknown":"warns","upstream":"example:demo","versioning":"numeric"}}"#;
fn engine() -> Version {
    Version::parse(b"0.1.0").unwrap()
}
fn compiled(s: &str) -> Vec<u8> {
    compile(s).unwrap().bytes().to_vec()
}
fn replace(key: &str, with: &str) -> String {
    assert!(SOURCE.contains(key));
    SOURCE.replace(key, with)
}
fn err_at(doc: &str, expected: &str) {
    let e = compile(doc).unwrap_err();
    let span = e.span.unwrap();
    assert_eq!(
        &doc[span.start() as usize..span.end() as usize],
        expected,
        "{e}"
    );
}
#[test]
fn rfc_preimage_digest_and_embedded_identity() {
    assert_eq!(GOLDEN.len(), 405);
    assert_eq!(compiled(SOURCE), GOLDEN);
    let pack = load_embedded(GOLDEN, &engine()).unwrap();
    assert_eq!(
        pack.sha256(),
        "d86b5cd30b0725c29b8b25d63c6c45131db46dcaa551d773518cbbc3095c16c2"
    );
    assert!(!pack.admission().is_local);
    assert_eq!(pack.admission().revision, 1);
    assert!(load_embedded(GOLDEN, &Version::parse(b"0.0.9").unwrap()).is_err());
    let alias = SOURCE
        .replace("pack = 1\nid = \"demo\"", "id = 'demo'\npack = 0x1")
        .replace("\"[int]\"", "{ item = { type = 'int' }, secret = false }")
        .replace("0.1.0", "V00.001.00")
        .replace("key.rulers", "open = false\nkey.rulers")
        .replace('\n', "\r\n");
    assert_eq!(
        compiled(&format!("\u{feff}# identity ignores trivia\r\n{alias}")),
        GOLDEN
    );
}

const EXTENSIONS: &str = r#"
key."a.b" = { any = [{ enum = [-9223372036854775808, 10, 2] }, "bool"], doc = "line\n\t\"\\é", secret = true, since = "v1", removed = "v4", deprecated = { since = "V3.00", note = "change", use = ["new", "a.b"] } }
key."𐀀" = { type = "int", min = 1, max = 9223372036854775807 }
key."" = "table"
key.map = { each = { open = true }, src = "s:config.md#map", key = { "*" = "null", src = "datetime" } }
key.records = { item = { each = "free" } }
"#;
#[test]
fn full_schema_roundtrip_and_normalized_set_identity() {
    static DOC: LazyLock<String> = LazyLock::new(|| {
        format!("{SOURCE}{EXTENSIONS}")
            .replace("watch = [\"config.md\"]", "watch = ['next.md','config.md']")
            .replace(
                "match = [\"{config}/demo.toml\"]",
                "match = ['{config}/demo.toml','*.cfg']",
            )
            .replace(
                "[coverage]",
                "[tool.probe]\nbin='Hx+2'\nargs='-V'\n[coverage]",
            )
    });
    static ARTIFACT: LazyLock<CompiledPack> = LazyLock::new(|| compile(&DOC).unwrap());
    let doc = DOC.as_str();
    let bytes = ARTIFACT.bytes();
    let text = std::str::from_utf8(bytes).unwrap();
    assert!(text.contains(r#""doc":"line\u000a\u0009\"\\é""#));
    assert!(text.find('').unwrap() < text.find('𐀀').unwrap());
    assert!(text.contains(r#""enum":[-9223372036854775808,10,2]"#));
    let admitted = load_embedded(bytes, &engine()).unwrap();
    let m = admitted.manifest();
    assert_eq!(m.tool.probe.as_ref().unwrap().bin, "Hx+2");
    let SchemaKind::Table { keys, .. } = &m.file["config"].root.kind else {
        panic!("table")
    };
    let field = &keys["a.b"];
    assert!(field.secret);
    assert_eq!(
        field
            .deprecated
            .as_ref()
            .unwrap()
            .replacement
            .as_ref()
            .unwrap(),
        &["new", "a.b"]
    );
    let SchemaKind::Any(alts) = &field.kind else {
        panic!("any")
    };
    assert!(alts.iter().any(
        |s| matches!(&s.kind,SchemaKind::Enum(choices) if choices.contains(&Literal::Int(i64::MIN)))
    ));
    let SchemaKind::Table {
        keys: literal_keys,
        each: Some(fallback),
    } = &keys["map"].kind
    else {
        panic!("map")
    };
    assert!(literal_keys.contains_key("*"));
    assert!(
        matches!(&fallback.kind,SchemaKind::Table{each:Some(e),..} if matches!(e.kind,SchemaKind::Free))
    );
    let alias = doc
        .replace(
            "[-9223372036854775808, 10, 2] }, \"bool\"",
            "[2, 10, -9223372036854775808] }, \"bool\"",
        )
        .replace(
            "[{ enum = [2, 10, -9223372036854775808] }, \"bool\"]",
            "['bool', { enum = [2, 10, -9223372036854775808] }]",
        )
        .replace(
            "{ open = true }",
            "{ type = 'table', each = { type = 'free' } }",
        )
        .replace("'next.md','config.md'", "'config.md','next.md'")
        .replace(
            "'{config}/demo.toml','*.cfg'",
            "'*.cfg','{config}/demo.toml'",
        );
    assert_eq!(compile(&alias).unwrap().bytes(), bytes);
    for (before, after) in [
        ("min = 1", "min = 0"),
        ("secret = true", "secret = false"),
        ("#map", "#other"),
        ("key.\"a.b\"", "key.\"a/b\""),
        ("[\"new\", \"a.b\"]", "[\"a.b\", \"new\"]"),
        ("rev = \"v1\"", "rev = \"v1.0\""),
        ("max = 9223372036854775807", "max = 9223372036854775806"),
    ] {
        assert_ne!(compile(&doc.replace(before, after)).unwrap().bytes(), bytes);
    }
}
#[test]
fn dollar_in_a_filename_is_literal() {
    static BYTES: LazyLock<CompiledPack> =
        LazyLock::new(|| compile(&replace("{config}/demo.toml", "{config}/demo$.toml")).unwrap());
    let pack = load_embedded(BYTES.bytes(), &engine()).unwrap();
    assert_eq!(
        pack.manifest().file["config"].patterns,
        ["{config}/demo$.toml"]
    );
}

#[test]
fn malformed_declarations_refuse_at_the_author_span() {
    for (before, after, span) in [
        ("pack = 1", "pack = 2", "2"),
        ("id = \"demo\"", "id = 'Mixed'", "'Mixed'"),
        (
            "engine_min = \"0.1.0\"",
            "engine_min = '1.0-rc1'",
            "'1.0-rc1'",
        ),
        ("revision = 1", "revision = 4294967296", "4294967296"),
        ("versioning = \"numeric\"", "versioning = 'sem'", "'sem'"),
        (
            "[coverage]",
            "[tool.probe]\nbin='../hx'\nargs='-V'\n[coverage]",
            "'../hx'",
        ),
        (
            "[coverage]",
            "[tool.probe]\nbin='hx'\nargs='--version --flag'\n[coverage]",
            "'--version --flag'",
        ),
        ("[\"1.0\", \"v1\"]", "['2','1']", "'1'"),
        ("rev = \"v1\"", "rev = 'refs/heads/dev'", "'refs/heads/dev'"),
        ("rev = \"v1\"", "rev = 'refs/tags/'", "'refs/tags/'"),
        ("rev = \"v1\"", "rev = 'refs/tags/a//b'", "'refs/tags/a//b'"),
        (
            "{config}/demo.toml",
            "{config}/$DIR/demo",
            "\"{config}/$DIR/demo\"",
        ),
        (
            "[\"config.md\"]",
            "['docs/../config.md']",
            "'docs/../config.md'",
        ),
        (
            "[\"config.md\"]",
            "['config.md',\"config.md\"]",
            "\"config.md\"",
        ),
        ("format = \"toml\"", "format = 'json'", "'json'"),
        (
            "{config}/demo.toml",
            "{config}/**/demo.toml",
            "\"{config}/**/demo.toml\"",
        ),
        ("s:config.md", "s:missing", "\"s:missing\""),
        ("s:config.md", "unknown:config.md", "\"unknown:config.md\""),
        ("s:config.md", "s:config.md#", "\"s:config.md#\""),
        ("key.rulers", "extra=0\nkey.rulers", "extra"),
    ] {
        err_at(&replace(before, after), span);
    }
    for (declaration, span) in [
        ("'[intr]'", "'[intr]'"),
        ("'[ int ]'", "'[ int ]'"),
        ("{enum=[]}", "[]"),
        ("{enum=[true,0]}", "0"),
        ("{enum=[1,0x1]}", "0x1"),
        ("{any=['bool']}", "['bool']"),
        ("{any=['[int]',{item={type='int'}}]}", "{item={type='int'}}"),
        (
            "{any=['bool',{key={x={type='int',secret=false}},src='s:config.md'}]}",
            "secret",
        ),
        ("{item={type='bool',since='1'}}", "since"),
        ("{type='bool',item='int'}", "item"),
        ("{type='float',min=1}", "min"),
        ("{type='int',min=-1,max=-2}", "-2"),
        ("{open=false,each='free'}", "open"),
        ("{each='int'}", "each"),
        ("{key={x='int'}}", "key"),
        ("{type='free',removed='2'}", "removed"),
        ("{type='int',since='2',removed='2.0'}", "'2.0'"),
        ("{type='int',removed='2',deprecated={since='2'}}", "'2'"),
        ("{type='int',deprecated={since='2',use=[]}}", "[]"),
        ("{type='bool',doc=''}", "''"),
        ("{type='string',format='ipv4'}", "format"),
    ] {
        err_at(&replace("\"[int]\"", declaration), span);
    }
    assert!(
        compile(&format!("{SOURCE}key.rulers = 'bool'\n"))
            .unwrap_err()
            .span
            .is_some()
    );
    assert!(compile(&replace("src = \"s:config.md\"", "")).is_err());
}

#[test]
fn compiled_loader_never_trusts_valid_json_alone() {
    for bad in [
        br#"{"pack":1}"#.as_slice(),
        b"null",
        b"\xef\xbb\xbf{}",
        b"{broken",
    ] {
        assert!(load_embedded(bad, &engine()).is_err());
    }
    static MUTATIONS: LazyLock<[String; 6]> = LazyLock::new(|| {
        let canonical = std::str::from_utf8(GOLDEN).unwrap();
        [
            format!("{canonical}\n"),
            canonical.replace("\"revision\":1", "\"revision\":1,\"revision\":1"),
            canonical.replace("\"1\",\"1\"", "\"1.0\",\"1\""),
            canonical.replace("\"type\":\"int\"", "\"type\":\"integer\""),
            canonical.replace("\"type\":\"int\"", "\"secret\":false,\"type\":\"int\""),
            canonical.replace("s:config.md", "s:bad.md"),
        ]
    });
    for bad in MUTATIONS.iter() {
        assert!(load_embedded(bad.as_bytes(), &engine()).is_err());
    }
}
#[test]
fn shorthand_operational_limit_matches_compiled_reader() {
    // At depth six already (manifest/file/id/root/key/rulers). 121 nested items
    // bring the innermost int object to the reader's last admissible depth, 127.
    fn nested(n: usize) -> String {
        format!("\"{}int{}\"", "[".repeat(n), "]".repeat(n))
    }
    static EDGE: LazyLock<CompiledPack> =
        LazyLock::new(|| compile(&replace("\"[int]\"", &nested(121))).unwrap());
    assert!(load_embedded(EDGE.bytes(), &engine()).is_ok());
    for n in [122, 100_000] {
        let value = nested(n);
        err_at(&replace("\"[int]\"", &value), &value);
    }
}
