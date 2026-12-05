use std::{collections::BTreeMap, sync::LazyLock};

use deburr_engine::{FsRead, Layout, PackSource, PlanRow, WorkspaceRead, check, check_plan};
use deburr_kernel::{verdict::Sev, version::Version};
use deburr_model::{
    Pack, compile, load_embedded,
    report::{Code, Report},
};

const MANIFEST: &str = r#"
pack = 1
id = "demo"
revision = 1
engine_min = "0.1"
[tool]
upstream = "example:demo"
versioning = "numeric"
on-unknown = "ignores"
[coverage]
verified = ["2", "4"]
evidence = "reviewed"
[source.s]
kind = "docs"
rev = "v1"
watch = ["doc"]
[file.main]
format = "toml"
match = ["{config}/demo/*.toml", "{home}/.demo", "demo.*.toml"]
[file.main.root]
src = "s:doc"
key.scrolloff = "int"
key.'a.b' = "bool"
key.free = "free"
key.lanes = { item = { type = "int", min = 1, max = 3 } }
key.rows = { item = { src = "s:doc", key.count = "int" } }
key.choice = { any = [{ enum = ["a", "b"] }, "bool", "[int]"] }
key.old = { type = "int", since = "2", deprecated = { since = "3", use = ["new"] }, removed = "4" }
key.new = "int"
key.token = { type = "table", secret = true }
key.box = { src = "s:doc", key.pin = { type = "string", secret = true } }
key.entries = { src = "s:doc", key.builtin = "bool", each = "int" }
[file.overlap]
format = "toml"
match = ["demo.overlap.toml", "{home}/.other"]
[file.overlap.root]
src = "s:doc"
type = "table"
"#;

struct Packs;
impl PackSource for Packs {
    fn packs(&self) -> Result<&[Pack], String> {
        static BYTES: LazyLock<deburr_model::CompiledPack> =
            LazyLock::new(|| compile(MANIFEST).unwrap());
        static PACK: LazyLock<Pack> = LazyLock::new(|| {
            load_embedded(BYTES.bytes(), &Version::parse(b"0.1.0").unwrap()).unwrap()
        });
        Ok(std::slice::from_ref(&PACK))
    }
}

struct Inputs<'a>(&'a [(&'a str, &'a [u8])]);
impl FsRead for Inputs<'_> {
    fn discover(&self, paths: &[String]) -> Result<Vec<String>, String> {
        Ok(paths.to_vec())
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, text)| text.to_vec())
            .ok_or_else(|| format!("unreadable: {path}"))
    }
}

impl WorkspaceRead for Inputs<'_> {
    fn display(&self, source: &str) -> Result<String, String> {
        Ok(format!("checkout/{source}"))
    }

    fn read_source(&self, source: &str) -> Result<Vec<u8>, String> {
        self.read(source)
    }
}

fn mapped(destination: &str, source: &str) -> PlanRow {
    PlanRow::File {
        destination: destination.into(),
        source: source.into(),
    }
}

#[test]
fn projected_checks_use_workspace_sources_once_in_source_order() {
    let rows = vec![
        mapped("~/.demo", "z/base"),
        mapped("~/.config/demo/z.toml", "z/base"),
        mapped("~/.config/demo/b.toml", "a/winner"),
        mapped("~/demo.project.toml", "unmatched"),
        mapped("~/.wrong/demo/z.toml", "unmatched"),
        mapped("~/notes", "z/base"),
        PlanRow::Skip(deburr_engine::LayoutSkip {
            destination: "~/.fragment".into(),
            reason: "block fragment",
        }),
        mapped("/runner/.config/demo/b.toml", "absolute"),
    ];
    let run = check_plan(
        &Inputs(&[("z/base", b"scrollof = 1"), ("a/winner", b"old = 2")]),
        &Packs,
        rows,
        &BTreeMap::from([("demo".into(), "3".into())]),
        Sev::Error,
    )
    .unwrap();
    assert_eq!(run.status, 1);
    let r = run.report;
    assert_eq!(r.skipped, 1);
    assert_eq!(r.summary.files_checked, 2);
    assert_eq!(codes(&r), [Code::D001, Code::K001]);
    assert_eq!(r.diagnostics[0].file, "checkout/a/winner");
    assert_eq!(r.diagnostics[1].file, "checkout/z/base");
    assert!(
        r.diagnostics
            .iter()
            .all(|d| d.fix.is_none() && d.help.is_some())
    );
    assert_eq!(
        run.layout_skips
            .iter()
            .map(|s| s.destination.as_str())
            .collect::<Vec<_>>(),
        ["/runner/.config/demo/b.toml", "~/.fragment"]
    );
}

#[test]
fn incompatible_destinations_refuse_before_reading_the_source() {
    let rows = vec![mapped("~/.demo", "shared"), mapped("~/.other", "shared")];
    let error = check_plan(&Inputs(&[]), &Packs, rows, &BTreeMap::new(), Sev::Error).unwrap_err();
    assert!(error.contains("ambiguous") && error.contains("shared"));
}

fn run(
    files: &[(&str, &[u8])],
    paths: &[&str],
    version: &str,
    threshold: Sev,
) -> Result<(Report, u8), String> {
    let layout = Layout {
        project: "/work".into(),
        home: "/work/home".into(),
        config: "/work/home/.config".into(),
    };
    check(
        &Inputs(files),
        &Packs,
        &layout,
        &paths.iter().map(|p| p.to_string()).collect::<Vec<_>>(),
        &BTreeMap::from([("demo".into(), version.into())]),
        threshold,
    )
}
const PATH: &str = "home/.config/demo/config.toml";
fn one(text: &[u8], version: &str, threshold: Sev) -> (Report, u8) {
    run(&[(PATH, text)], &[PATH], version, threshold).unwrap()
}
fn codes(report: &Report) -> Vec<Code> {
    report.diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn table_in_place_of_scalar_points_to_its_declaration() {
    for (text, primary) in [
        ("scrolloff.unit = 1\n", "scrolloff"),
        ("[scrolloff]\nunit = 1\n", "[scrolloff]"),
        ("[[scrolloff]]\nunit = 1\n", "[[scrolloff]]"),
        ("scrolloff = { unit = 1 }\n", "{ unit = 1 }"),
    ] {
        let (report, status) = one(text.as_bytes(), "2", Sev::Error);
        assert_eq!(status, 1);
        assert_eq!(codes(&report), [Code::T001]);
        let loc = report.diagnostics[0].location.unwrap();
        assert_eq!(&text[loc.start as usize..loc.end as usize], primary);
    }
}

#[test]
fn full_path_matching_and_discovery_order() {
    let files: &[(&str, &[u8])] = &[
        (PATH, b"bad = 1"),
        ("home/.demo", b"scrolloff = 'bad'"),
        ("demo.x.toml", b""),
    ];
    let mut paths = [
        "unrelated/config.toml",
        PATH,
        PATH,
        "home/.demo",
        "demo.x.toml",
        "home/.config/demo/nested/a.toml",
    ];
    let a = run(files, &paths, "2", Sev::Error).unwrap();
    paths.reverse();
    let b = run(files, &paths, "2", Sev::Error).unwrap();
    assert_eq!(a.1, 1);
    assert_eq!(a.0.json(), b.0.json());
    assert_eq!(a.0.skipped, 2);
    assert_eq!(a.0.summary.files_checked, 3);
    assert_eq!(a.0.diagnostics[0].file, PATH);
    assert_eq!(a.0.diagnostics[1].file, "home/.demo");
    assert!(
        run(files, &[PATH, "demo.overlap.toml"], "2", Sev::Error)
            .unwrap_err()
            .contains("ambiguous")
    );
    assert!(
        run(files, &[PATH, "demo.unreadable.toml"], "2", Sev::Error)
            .unwrap_err()
            .contains("unreadable")
    );
}

#[test]
fn validating_exact_children_and_union_values() {
    let valid = "'a.b'=true\nfree={anything=[false]}\nchoice=[1,2]\nlanes=[]\nentries={own=2,builtin=true}\n";
    assert_eq!(one(valid.as_bytes(), "2", Sev::Error).1, 0);
    let text = "lanes=[2,'🦀',4]\r\nchoice=[2,false]\r\nentries={builtin=7,custom=true}\r\n[missing]\r\nx=1\r\n";
    let (report, _) = one(text.as_bytes(), "2", Sev::Error);
    assert_eq!(
        codes(&report),
        [
            Code::T001,
            Code::T002,
            Code::T002,
            Code::T001,
            Code::T001,
            Code::K002
        ]
    );
    let spans: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| {
            let l = d.location.unwrap();
            &text[l.start as usize..l.end as usize]
        })
        .collect();
    assert_eq!(spans, ["'🦀'", "4", "[2,false]", "7", "true", "missing"]);
    assert_eq!(report.diagnostics[1].location.unwrap().column, 14);
    let (report, _) = one(b"choice=1", "2", Sev::Error);
    assert_eq!(codes(&report), [Code::T001]);
}

#[test]
fn array_table_and_inline_table_errors_locate_the_inner_value() {
    for text in [
        "rows = [{ count = 1 }, { count = 'bad' }]",
        "[[rows]]\ncount=1\n[[rows]]\ncount='bad'\n",
    ] {
        let (report, status) = one(text.as_bytes(), "2", Sev::Error);
        assert_eq!(status, 1);
        assert_eq!(codes(&report), [Code::T001]);
        let loc = report.diagnostics[0].location.unwrap();
        assert_eq!(&text[loc.start as usize..loc.end as usize], "'bad'");
    }
}

#[test]
fn rename_edits_do_not_introduce_duplicate_keys_or_split_sections() {
    let (report, _) = one(
        b"scrolloff = 1\nscrollof = 2\nnew = 1\nold = 2\n[entris]\na=1\n[entris.child]\nx=1\n",
        "3",
        Sev::Error,
    );
    assert_eq!(codes(&report), [Code::K001, Code::D001, Code::K002]);
    assert!(
        report
            .diagnostics
            .iter()
            .all(|d| d.help.is_some() && d.fix.is_none())
    );
}

#[test]
fn versions_ranges_fixes_and_threshold() {
    let text = b"old = 1\nscrollof = 5";
    let (at, _) = one(text, "2", Sev::Error);
    assert_eq!(codes(&at), [Code::K001]);
    assert_eq!(
        at.diagnostics[0].fix.as_ref().unwrap().edits[0].text,
        "scrolloff"
    );
    let (deprecated, _) = one(text, "3", Sev::Error);
    assert_eq!(codes(&deprecated), [Code::D001, Code::K001]);
    assert_eq!(
        deprecated.diagnostics[0].fix.as_ref().unwrap().edits[0].text,
        "new"
    );
    assert_eq!(
        codes(&one(text, "1", Sev::Error).0),
        [Code::D002, Code::K001]
    );
    let (unknown, _) = one(text, "v2-beta", Sev::Error);
    assert_eq!(codes(&unknown), [Code::D003, Code::K001]);
    assert_eq!(unknown.files[0].version_source, "unknown");
    assert_eq!(unknown.files[0].tool_version, None);
    let (removed, _) = one(text, "5", Sev::Error);
    assert_eq!(removed.diagnostics[0].severity, Sev::Error);
    assert_eq!(removed.diagnostics[1].severity, Sev::Warning);
    assert_eq!(one(b"scrollof=1", "5", Sev::Error).1, 0);
    assert_eq!(one(b"scrollof=1", "5", Sev::Warning).1, 1);
}

#[test]
fn private_subtrees_adjacent_lines_and_parser_recovery() {
    let text = "token = { SENTINEL = 'SENTINEL' }\nbox = { pin = 'SENTINEL', typo = true }\nscrollof = 5\n";
    let (report, _) = one(text.as_bytes(), "2", Sev::Error);
    assert_eq!(codes(&report), [Code::K001, Code::K001, Code::K001]);
    assert!(report.diagnostics[0].snippet.is_none());
    assert!(report.diagnostics[1].snippet.is_none());
    assert_eq!(
        report.diagnostics[2].snippet.as_deref(),
        Some("scrollof = 5")
    );
    assert!(!format!("{report:?}").contains("SENTINEL"));
    let multiline = "box = { pin = '''SENTINEL\nSENTINEL''', other = 1 }\n";
    let (report, _) = one(multiline.as_bytes(), "2", Sev::Error);
    assert_eq!(codes(&report), [Code::K001]);
    assert!(report.diagnostics[0].snippet.is_none());
    assert!(!format!("{report:?}").contains("SENTINEL"));
    let (bad, status) = one(b"[token]\nSENTINEL = 'unterminated\n", "9", Sev::Error);
    assert_eq!(status, 1);
    assert!(
        bad.diagnostics
            .iter()
            .all(|d| d.code == Code::S001 && d.snippet.is_none())
    );
    assert!(!format!("{bad:?}").contains("SENTINEL"));
    let (duplicate, status) = one(b"x=1\nx=2\n", "2", Sev::Error);
    assert_eq!(status, 1);
    assert!(duplicate.diagnostics.iter().all(|d| d.code == Code::S001));
    let (encoding, status) = one(b"\xff", "9", Sev::Error);
    assert_eq!(status, 1);
    assert_eq!(codes(&encoding), [Code::S003]);
    assert!(encoding.diagnostics[0].location.is_none());
}
