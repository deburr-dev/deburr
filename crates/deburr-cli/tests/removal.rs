//! No release pack asserts a removal yet. Exercise that wire case with an explicitly
//! test-only format-1 manifest instead of inventing an upstream lifecycle boundary.
use deburr_cli::{CheckArgs, check, pack_error};
use deburr_engine::{FsRead, Layout, PackSource};
use deburr_kernel::{verdict::Sev, version::Version};
use deburr_model::{Pack, compile, load_embedded};
use serde_json::{Value, json};

const MANIFEST: &str = r#"pack = 1
id = "example"
revision = 1
engine_min = "0.1"
tool = { upstream = "example", versioning = "numeric", on-unknown = "rejects" }
coverage = { verified = ["2", "2"], evidence = "reviewed" }
source.docs = { kind = "docs", rev = "v2", watch = ["config.md"] }
[file.config]
format = "toml"
match = ["example.toml"]
[file.config.root]
src = "docs:config.md"
key.old = { type = "bool", removed = "2" }
"#;

struct SingleFile;
impl FsRead for SingleFile {
    fn discover(&self, paths: &[String]) -> Result<Vec<String>, String> {
        Ok(paths.to_owned())
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        match path {
            "example.toml" => Ok(b"old = true\n".to_vec()),
            _ => Err("no such file".into()),
        }
    }
}
struct Source(Pack);
impl PackSource for Source {
    fn packs(&self) -> Result<&[Pack], String> {
        Ok(std::slice::from_ref(&self.0))
    }
}

#[test]
fn removed_key_remains_a_located_error_at_the_exact_boundary() {
    static ARTIFACT: std::sync::LazyLock<deburr_model::CompiledPack> =
        std::sync::LazyLock::new(|| compile(MANIFEST).unwrap());
    let pack = Source(load_embedded(ARTIFACT.bytes(), &Version::parse(b"0.1.0").unwrap()).unwrap());
    let layout = Layout {
        project: "/project".into(),
        home: "/home".into(),
        config: "/home/.config".into(),
    };
    let mut args = CheckArgs {
        home: None,
        plan: None,
        paths: vec!["example.toml".into()],
        versions: [("example".into(), "2".into())].into(),
        json: true,
        fail_on: Sev::Error,
    };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    assert_eq!(
        check(
            &SingleFile,
            &pack,
            &layout,
            &args,
            &mut stdout,
            &mut stderr,
            false
        )
        .unwrap(),
        1
    );
    let f: Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(
        f["diagnostics"],
        json!([{"code":"DBR-D003", "rule":"removed-key", "message":"`old` was removed in version 2", "file":"example.toml", "severity":"error", "standing":"verified", "start":0, "end":3, "line":1, "column":1, "end_line":1, "end_column":4, "notes":["example 2 (caller)"], "labels":[], "help":null, "fix":null}])
    );
    assert!(stderr.is_empty());
    stdout.clear();
    args.json = false;
    assert_eq!(
        check(
            &SingleFile,
            &pack,
            &layout,
            &args,
            &mut stdout,
            &mut stderr,
            false
        )
        .unwrap(),
        1
    );
    assert!(stdout.is_empty());
    assert_eq!(
        String::from_utf8(stderr).unwrap(),
        format!(
            "error[DBR-D003]: `old` was removed in version 2\n --> example.toml:1:1\n  |\n1 | old = true\n  | ^^^\n  |\n  = note: example 2 (caller)\n\n1 file checked; 1 error, 0 warnings, 0 infos; 0 skipped\nexample 2 (caller, verified); pack example r1 sha256:{} (embedded)\n",
            pack.0.sha256()
        )
    );
}

#[test]
fn pack_compiler_refusals_point_to_the_invalid_author_declaration() {
    let source = MANIFEST.replace("removed = \"2\"", "removed = \"bad-version\"");
    let error = compile(&source).unwrap_err();
    let rendered = pack_error("example/pack.toml", &source, &error);
    assert!(rendered.contains("example/pack.toml:13:"), "{rendered}");
    assert!(rendered.contains("removed = \"bad-version\""));
    assert!(rendered.contains('^'));
}
