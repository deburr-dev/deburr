//! Real and malformed configs: spans, laws, errors as data. Fixtures: `tests/fixtures/owner`
//! (the owner's helix, starship, atuin, tuicr configs, read and found free of secrets) and
//! `tests/fixtures/old` (the 190 TOML fixtures of the deleted griplint crate, at `353d4500^`,
//! MIT and the owner's; names are `tool--case--file`).

use crate::common::{corpus, laws_all, laws_total};
use deburr_syntax::{Format, Kind, Seg, parse};

#[test]
fn owner_configs_parse_clean_with_every_law() {
    let files = corpus("owner");
    assert!(files.len() >= 7);
    for (name, text) in files {
        let tree =
            std::panic::catch_unwind(|| laws_all(&text)).unwrap_or_else(|_| panic!("{name}"));
        assert!(!tree.nodes().is_empty(), "{name}");
    }
}

#[test]
fn old_corpus_parse_errors_are_exactly_the_malformed_files() {
    let files = corpus("old");
    assert_eq!(files.len(), 190);
    let mut bad = 0;
    for (name, text) in &files {
        let (_, errors) = laws_total(text);
        if name.contains("--parse-error--") {
            assert!(!errors.is_empty(), "{name} must report an error");
            assert!(errors.iter().all(|e| e.code == "DBR-S001"));
            bad += 1;
        } else if name.contains("ignored-") {
            // Deliberately not a config of the tool (may not be TOML): total, laws hold.
        } else {
            assert!(errors.is_empty(), "{name}: {errors:?}");
            laws_all(text);
        }
    }
    assert!(bad >= 19, "{bad}");
}

#[test]
fn helix_config_spans_are_exact() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/owner/helix--config.toml"),
    )
    .unwrap();
    let (tree, errors) = parse(Format::Toml, &text);
    assert!(errors.is_empty());
    let id = tree
        .get(&[Seg::Key("editor"), Seg::Key("line-number")])
        .expect("editor.line-number");
    let node = tree.node(id).unwrap();
    let entry = node.entry.as_ref().unwrap();
    let cut = |s: deburr_kernel::span::Span| &text[s.start() as usize..s.end() as usize];
    assert_eq!(cut(entry.key_span), "line-number");
    assert_eq!(cut(node.span), "\"relative\"");
    assert_eq!(cut(entry.whole), "line-number = \"relative\"");
    assert_eq!(node.kind, Kind::Str("relative".into()));
    let editor = tree.get(&[Seg::Key("editor")]).unwrap();
    let Kind::Table { header, origin, .. } = &tree.node(editor).unwrap().kind else {
        panic!()
    };
    assert_eq!(*origin, deburr_syntax::TableOrigin::Header);
    assert_eq!(cut(header.unwrap()), "[editor]");
}
