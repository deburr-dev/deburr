//! Totality and recovery under hostile input: random documents (model-based), mutations of the
//! corpus and noise never panic and always satisfy the laws that hold for every input.
//! Deterministic (fixed seeds), so a failure replays.

use crate::common::{Rng, corpus, laws_all, laws_total};
use deburr_syntax::{Format, Kind, NodeId, Seg, Tree, parse};

// ---- model-based: render a random document, parse it, compare with the model -----------------

#[derive(Debug, Clone)]
enum V {
    Int(i64),
    Bool(bool),
    Str(String),
    Arr(Vec<V>),
    Tab(Vec<(String, V)>),
}

fn key(rng: &mut Rng, used: &mut Vec<String>) -> String {
    loop {
        let k = match rng.below(4) {
            0 => format!("k{}", rng.below(50)),
            1 => format!("\"q {}\"", rng.below(50)),
            2 => format!("'l-{}'", rng.below(50)),
            _ => format!("\"ü{}\"", rng.below(50)),
        };
        let name = k.trim_matches(|c| c == '"' || c == '\'').to_string();
        if !used.contains(&name) {
            used.push(name);
            return k;
        }
    }
}

fn scalar(rng: &mut Rng) -> V {
    match rng.below(3) {
        0 => V::Int(rng.next() as i64 % 100_000),
        1 => V::Bool(rng.chance(50)),
        _ => V::Str(["", "a b", "é☃😀", "x\\ty"][rng.below(4)].to_string()),
    }
}

fn value(rng: &mut Rng, depth: usize) -> V {
    if depth == 0 || rng.chance(50) {
        return scalar(rng);
    }
    if rng.chance(50) {
        V::Arr((0..rng.below(4)).map(|_| value(rng, depth - 1)).collect())
    } else {
        let mut used = Vec::new();
        V::Tab(
            (0..rng.below(4))
                .map(|_| (key(rng, &mut used), value(rng, depth - 1)))
                .collect(),
        )
    }
}

fn render(v: &V, out: &mut String) {
    match v {
        V::Int(i) => out.push_str(&i.to_string()),
        V::Bool(b) => out.push_str(&b.to_string()),
        V::Str(s) => {
            out.push('"');
            out.push_str(s);
            out.push('"');
        }
        V::Arr(items) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(" , ");
                }
                render(x, out);
            }
            out.push(']');
        }
        V::Tab(entries) => {
            out.push_str("{ ");
            for (i, (k, x)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(k);
                out.push_str(" = ");
                render(x, out);
            }
            out.push_str(" }");
        }
    }
}

fn agrees(tree: &Tree, id: NodeId, v: &V) {
    let node = tree.node(id).unwrap();
    match (v, &node.kind) {
        (V::Int(i), Kind::Int(j)) => assert_eq!(i128::from(*i), *j),
        (V::Bool(a), Kind::Bool(b)) => assert_eq!(a, b),
        (V::Str(a), Kind::Str(b)) => assert_eq!(a.replace("\\t", "\t"), **b),
        (V::Arr(items), Kind::Array(ids)) => {
            assert_eq!(items.len(), ids.len());
            for (x, i) in items.iter().zip(ids) {
                agrees(tree, *i, x);
            }
        }
        (V::Tab(entries), Kind::Table { entries: ids, .. }) => {
            assert_eq!(entries.len(), ids.len());
            for (k, x) in entries {
                let name = k.trim_matches(|c| c == '"' || c == '\'');
                let child = tree.get(&[Seg::Key(name)]).map(|_| ());
                let _ = child;
                let found = ids
                    .iter()
                    .find(|i| tree.node(**i).unwrap().entry.as_ref().unwrap().key.as_str() == name);
                agrees(tree, *found.expect("key present"), x);
            }
        }
        other => panic!("kind mismatch {other:?}"),
    }
}

#[test]
fn random_documents_agree_with_their_model_and_satisfy_every_law() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        let mut used = Vec::new();
        let mut doc = String::new();
        let mut model = Vec::new();
        for _ in 0..rng.below(6) {
            let k = key(&mut rng, &mut used);
            let v = value(&mut rng, 3);
            doc.push_str(&k);
            doc.push_str(" = ");
            render(&v, &mut doc);
            doc.push('\n');
            model.push((k, v));
        }
        let tree = laws_all(&doc);
        agrees(&tree, tree.root, &V::Tab(model));
    }
}

// ---- totality: mutations and noise ----------------------------------------------------------

fn mutate(rng: &mut Rng, text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let junk = [
        '[', ']', '{', '}', '=', '"', '\'', '#', '\n', '\r', ',', '.', 'é', '😀', '\0', '\\', '-',
        '0', 'x', ' ',
    ];
    for _ in 0..=rng.below(4) {
        if chars.is_empty() {
            chars.push('=');
            continue;
        }
        let i = rng.below(chars.len());
        match rng.below(4) {
            0 => {
                chars.remove(i);
            }
            1 => chars.insert(i, junk[rng.below(junk.len())]),
            2 => chars.truncate(i),
            _ => {
                let j = rng.below(chars.len());
                chars.swap(i, j);
            }
        }
    }
    chars.into_iter().collect()
}

#[test]
fn mutated_corpus_never_panics_and_keeps_the_total_laws() {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    let files: Vec<String> = corpus("owner")
        .into_iter()
        .chain(corpus("old").into_iter().step_by(4))
        .map(|(_, t)| t)
        .collect();
    let mut with_errors = 0;
    for round in 0..4000 {
        let base = &files[round % files.len()];
        let text = mutate(&mut rng, base);
        let (tree, errors) = laws_total(&text);
        assert_eq!(
            parse(Format::Toml, &text),
            (tree, errors.clone()),
            "deterministic"
        );
        with_errors += usize::from(!errors.is_empty());
    }
    assert!(
        with_errors > 500,
        "mutations should often break the file: {with_errors}"
    );
}

#[test]
fn random_noise_never_panics() {
    let mut rng = Rng(0x0123_4567_89AB_CDEF);
    let alphabet: Vec<char> = "ab1 \n\t=[]{}\"'#.,-+_:\\é😀TZe0x".chars().collect();
    for _ in 0..4000 {
        let len = rng.below(60);
        let text: String = (0..len)
            .map(|_| alphabet[rng.below(alphabet.len())])
            .collect();
        laws_total(&text);
    }
}

#[test]
fn deep_nesting_is_total() {
    for depth in [1usize, 50, 100, 200] {
        let open = "[".repeat(depth);
        let close = "]".repeat(depth);
        laws_total(&format!("a = {open}1{close}\n"));
        laws_total(&format!("a = {open}1\n"));
        laws_total(&format!(
            "a = {}1{}\n",
            "{ a = ".repeat(depth),
            " }".repeat(depth)
        ));
    }
}
