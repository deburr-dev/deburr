use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    os::unix::{ffi::OsStringExt, fs::symlink},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const BIN: &str = env!("CARGO_BIN_EXE_deburr");
const CONFIG: &str = "home/.config/helix/config.toml";
const LANGUAGES: &str = "home/.config/helix/languages.toml";
const TUICR: &str = "home/.config/tuicr/config.toml";
const SENTINEL: &str = "TEST-PRIVATE-MARKER-197";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}
fn run(cwd: &Path, args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(BIN)
        .current_dir(cwd)
        .args(args)
        .env_clear()
        .env("HOME", cwd)
        .env("NO_COLOR", "")
        .env("CI", "true")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    if let Err(e) = pipe.write_all(stdin) {
        // A usage conflict is rejected without waiting for stdin.
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe);
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}
fn frame(out: &Output, code: i32) -> Value {
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout.last(), Some(&b'\n'));
    assert!(!out.stdout.contains(&0x1b));
    serde_json::from_slice(&out.stdout).unwrap()
}
fn failed(out: &Output) {
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.is_empty());
}
fn request(cwd: &Path, paths: &[&str], versions: Value, args: &[&str]) -> Output {
    let mut cli = vec!["check", "--request", "-"];
    cli.extend_from_slice(args);
    let req = json!({"schema":"deburr.request/v1","paths":paths,"layout":{"home":"home"},"tool_versions":versions,"probe":false});
    run(cwd, &cli, &serde_json::to_vec(&req).unwrap())
}

struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "deburr-cmd-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
    fn put(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn deployment_row(destination: &str, mode: &str, source: &str) -> Value {
    json!({"destination":destination, "action":"nothing", "mode":mode, "kind":"file",
        "source":source, "tool":null, "takes_over":false, "unprobed":false})
}

fn work_plan(rows: &[Value]) -> Value {
    json!({"diagnostics":[], "plan":{"format":1, "environment":"work", "new_generation":false,
        "pending":false, "nothing":true, "hooks":[], "unprobed":[], "destinations":rows}})
}

#[test]
fn saved_plan_uses_workspace_bytes_never_destinations_or_lock_versions() {
    let tree = Tree::new();
    let source = "repo/layer/override";
    let typo = "# π\n[editor]\nscrollof = 5\n";
    tree.put(source, typo);
    // Different bytes at both plausible fallback locations must not change the answer.
    tree.put(".config/helix/config.toml", "[editor]\nscrolloff = 5\n");
    tree.put(
        "repo/home/.config/helix/config.toml",
        "[editor]\nscrolloff = 6\n",
    );
    tree.put("repo/gripsack.lock", "not a valid lock");
    let rows = [
        deployment_row("~/.profile", "block", "not-a-complete-config"),
        deployment_row("~/.config/helix/config.toml", "link", "layer/override"),
        deployment_row("~/unmatched.txt", "copy", "unmatched"),
    ];
    let plan = work_plan(&rows).to_string();
    tree.put("saved.json", &plan);
    let options = [
        "check",
        "--format",
        "json",
        "--layout",
        "gripsack=work",
        "--gripsack-plan",
    ];
    let from_file = run(
        &tree.0,
        &[options.as_slice(), &["saved.json", "repo"]].concat(),
        b"",
    );
    let from_stdin = run(
        &tree.0,
        &[options.as_slice(), &["-", "repo"]].concat(),
        plan.as_bytes(),
    );
    assert_eq!(from_file.stdout, from_stdin.stdout);
    let report = frame(&from_stdin, 1);
    assert_eq!(report["summary"]["files_checked"], 1);
    assert_eq!(report["skipped"], 1);
    assert_eq!(report["layout_skips"][0]["destination"], "~/.profile");
    assert_eq!(report["files"][0]["path"], source);
    assert_eq!(report["files"][0]["version_source"], "unknown");
    let d = &report["diagnostics"][0];
    assert_eq!(
        (&d["file"], &d["code"]),
        (&json!(source), &json!("DBR-K001"))
    );
    assert_eq!(d["start"], typo.find("scrollof").unwrap());
    assert_eq!(d["end"], typo.find(" = 5").unwrap());
    assert_eq!(d["line"], 3);
    assert_eq!(d["fix"], Value::Null);
    assert_eq!(fs::read(tree.0.join(source)).unwrap(), typo.as_bytes());
    let human = run(
        &tree.0,
        &[
            "check",
            "--layout",
            "gripsack",
            "--gripsack-plan",
            "saved.json",
            "repo",
        ],
        b"",
    );
    assert_eq!(human.status.code(), Some(1));
    let rendered = String::from_utf8(human.stderr).unwrap();
    assert!(rendered.contains(source) && rendered.contains("~/.profile"));
}

#[test]
fn refused_plan_never_returns_partial_success_or_falls_back_to_home() {
    let tree = Tree::new();
    tree.put("repo/checked", "[editor]\nscrollof = 5\n");
    let helix = deployment_row("~/.config/helix/config.toml", "copy", "checked");
    let args = [
        "check",
        "--layout",
        "gripsack=work",
        "--gripsack-plan",
        "-",
        "--format",
        "json",
        "repo",
    ];
    for other in [
        deployment_row("~/.config/strop/config.toml", "copy", "checked"),
        deployment_row("~/.config/helix/languages.toml", "copy", "missing"),
        deployment_row("~/.config/helix/languages.toml", "copy", "../outside"),
        helix.clone(),
    ] {
        let plan = work_plan(&[helix.clone(), other]);
        failed(&run(&tree.0, &args, plan.to_string().as_bytes()));
    }
    let base = work_plan(&[helix]).to_string();
    for invalid in [
        base.replace("\"work\"", "\"laptop\""),
        base.replace("\"format\":1", "\"format\":2"),
        base.replace("\"format\":1", "\"format\":1,\"format\":1"),
        format!("{base} null"),
        "{}".to_owned(),
    ] {
        failed(&run(&tree.0, &args, invalid.as_bytes()));
    }
    failed(&run(
        &tree.0,
        &[args.as_slice(), &["--request", "-"]].concat(),
        base.as_bytes(),
    ));
}

#[test]
fn strict_requests_refuse_malformed_or_ambiguous_inputs_before_checking() {
    let base = r#"{"schema":"deburr.request/v1","paths":["home"]"#;
    for tail in [
        r#", "schema":"deburr.request/v1"}"#,
        r#", "paths":["."]}"#,
        r#", "tool_versions":{"hx":"1","\u0068x":"2"}}"#,
        r#", "layout":{"home":"home","home":"."}}"#,
        r#", "layout":{"home":"home","other":true}}"#,
        r#", "layout":null}"#,
        r#", "layout":["home"]}"#,
        r#", "probe":null}"#,
        r#", "probe":"false"}"#,
        r#", "plan":{}}"#,
        "} {}",
        "",
    ] {
        failed(&run(
            &fixtures(),
            &["check", "--format", "json", "--request", "-"],
            format!("{base}{tail}").as_bytes(),
        ));
    }
    for bad in [
        r#"["deburr.request/v1",["home"]]"#,
        r#"{"schema":"deburr.request/v2","paths":["home"]}"#,
        r#"{"schema":"deburr.request/v1","paths":[]}"#,
        r#"{"schema":"deburr.request/v1","paths":[""]}"#,
        r#"{"schema":"deburr.request/v1"}"#,
    ] {
        failed(&run(
            &fixtures(),
            &["check", "--request", "-"],
            bad.as_bytes(),
        ));
    }
    for extra in [
        &["home"][..],
        &["--layout", "live"],
        &["--tool-version", "helix=1"],
    ] {
        failed(&request(&fixtures(), &["home"], json!({}), extra));
    }
}

#[test]
fn request_bytes_fixes_and_order_are_stable_across_overlapping_roots() {
    let tree = Tree::new();
    let text = "# π\r\neditor = { \"😎\" = 1, scrollof = 5 }\r\n";
    tree.put(CONFIG, text);
    tree.put("home/unmatched.toml", "[malformed");
    let version = json!({"helix":"25.07.1"});
    let a = request(
        &tree.0,
        &["home", CONFIG, "home/./unmatched.toml"],
        version.clone(),
        &["--format", "json=v1"],
    );
    let abs = tree.0.join(CONFIG);
    let b = request(
        &tree.0,
        &[abs.to_str().unwrap(), "home/unmatched.toml", "home"],
        version,
        &["--format", "json"],
    );
    assert_eq!(a.stdout, b.stdout);
    let report = frame(&a, 1);
    assert_eq!(report["skipped"], 1);
    assert_eq!(
        report["summary"],
        json!({"errors":2,"warnings":0,"infos":0,"files_checked":1})
    );
    let d = &report["diagnostics"][1];
    assert_eq!(d["file"], CONFIG);
    let start = text.find("scrollof").unwrap();
    assert_eq!(d["start"], start);
    assert_eq!(d["end"], start + 8);
    let column = text[..start]
        .split('\n')
        .next_back()
        .unwrap()
        .chars()
        .count()
        + 1;
    assert_eq!(d["line"], 2);
    assert_eq!(d["column"], column);
    assert_eq!(d["end_column"], column + 8);
    assert_eq!(
        d["fix"]["edits"],
        json!([{"start":start,"end":start+8,"text":"scrolloff"}])
    );
    assert_eq!(fs::read(tree.0.join(CONFIG)).unwrap(), text.as_bytes());
}

#[test]
fn versions_and_thresholds_do_not_drop_findings_or_fabricate_versions() {
    let tree = Tree::new();
    tree.put(CONFIG, "[editor]\nscrollof = 5\n");
    let a = request(
        &tree.0,
        &[CONFIG],
        json!({"helix":"0.1"}),
        &["--format", "json"],
    );
    let b = request(
        &tree.0,
        &[CONFIG],
        json!({"helix":"0.1"}),
        &["--format", "json", "--fail-on", "warning"],
    );
    assert_eq!(frame(&a, 0), frame(&b, 1));
    let f = frame(&a, 0);
    assert_eq!(f["diagnostics"][0]["standing"], "unverified-version");
    assert_eq!(f["summary"]["warnings"], 1);
    let f = frame(
        &request(
            &tree.0,
            &[CONFIG],
            json!({"helix":"not a version"}),
            &["--locked", "--format", "json"],
        ),
        1,
    );
    assert_eq!(f["files"][0]["tool_version"], Value::Null);
    assert_eq!(f["files"][0]["version_source"], "unknown");
    assert_eq!(f["files"][0]["standing"], "assumed-version");
    tree.put("home/plain", "bad toml = =");
    let f = frame(
        &request(&tree.0, &["home/plain"], json!({}), &["--format", "json"]),
        0,
    );
    assert_eq!(
        (
            f["files"].clone(),
            f["packs"].clone(),
            f["diagnostics"].clone(),
            f["skipped"].clone()
        ),
        (json!([]), json!([]), json!([]), json!(1))
    );
    failed(&request(
        &tree.0,
        &[CONFIG, "missing"],
        json!({}),
        &["--format", "json"],
    ));
}

#[test]
fn no_sentinel_in_either_stream_even_for_malformed_multiline_secrets() {
    let tree = Tree::new();
    for text in [
        format!("[language-server.example]\nenvironment = {{ X = [\"{SENTINEL}\"] }}\n"),
        format!("[language-server.example]\nconfig = '''\n{SENTINEL}\n'''\nargs = false\n"),
        format!("[language-server.example]\nenvironment = {{ X = \"{SENTINEL}\n"),
    ] {
        tree.put(LANGUAGES, text);
        for fmt in ["human", "json"] {
            let out = request(
                &tree.0,
                &[LANGUAGES],
                json!({"helix":"25.07.1"}),
                &["--format", fmt],
            );
            assert_eq!(out.status.code(), Some(1));
            for stream in [&out.stdout, &out.stderr] {
                assert!(!String::from_utf8_lossy(stream).contains(SENTINEL));
            }
        }
    }
}

#[test]
fn encoding_and_unrepresentable_paths_are_not_silently_replaced() {
    let tree = Tree::new();
    tree.put(CONFIG, b"#\xff\xfe\n");
    let f = frame(
        &request(&tree.0, &[CONFIG], json!({}), &["--format", "json"]),
        1,
    );
    let d = &f["diagnostics"][0];
    assert_eq!(d["code"], "DBR-S003");
    for k in ["start", "end", "line", "column", "end_line", "end_column"] {
        assert_eq!(d.get(k), Some(&Value::Null));
    }
    fs::write(tree.0.join("home").join(OsString::from_vec(vec![0xff])), "").unwrap();
    failed(&request(
        &tree.0,
        &["home"],
        json!({}),
        &["--format", "json"],
    ));
}

#[test]
fn live_roots_and_explicit_paths_keep_filesystem_semantics() {
    let tree = Tree::new();
    tree.put(CONFIG, "[editor]\nscrollof = 5\n");
    tree.put("notes.txt", "");
    fs::create_dir(tree.0.join("home/other")).unwrap();
    let output = Command::new(BIN)
        .current_dir(&tree.0)
        .env_clear()
        .env("HOME", tree.0.join("home/other/.."))
        .env("XDG_CONFIG_HOME", tree.0.join("home/other/../.config"))
        .args(["check", "--format", "json", CONFIG])
        .output()
        .unwrap();
    let report = frame(&output, 1);
    assert_eq!(report["summary"]["files_checked"], 1);
    assert_eq!(report["diagnostics"][0]["code"], "DBR-K001");
    for bad in ["notes.txt/", "notes.txt/."] {
        failed(&run(
            &tree.0,
            &["check", "--format", "json", "notes.txt", bad],
            b"",
        ));
    }
}

#[test]
fn recursive_input_never_opens_a_link_outside_its_root_or_recurses_in_a_link_loop() {
    let tree = Tree::new();
    tree.put("outside", "[editor]\nscrollof = 5\n");
    fs::create_dir_all(tree.0.join("home/.config/helix")).unwrap();
    symlink(".", tree.0.join("home/loop")).unwrap();
    symlink("../../../outside", tree.0.join(CONFIG)).unwrap();
    failed(&request(
        &tree.0,
        &["home"],
        json!({}),
        &["--format", "json"],
    ));
    fs::remove_file(tree.0.join(CONFIG)).unwrap();
    tree.put("home/shared", "[editor]\nscrolloff = 5\n");
    symlink("../../shared", tree.0.join(CONFIG)).unwrap();
    let f = frame(
        &request(&tree.0, &["home"], json!({}), &["--format", "json"]),
        0,
    );
    assert_eq!(f["files"][0]["path"], CONFIG);
    assert_eq!(f["skipped"], 1); // shared file is unmatched; the loop is not a file.
}

fn exact_reports(cwd: &Path, versions: Value, json_template: &str, human_template: &str) {
    let version = run(cwd, &["--version"], b"");
    assert!(version.status.success() && version.stderr.is_empty());
    let inventory = String::from_utf8(version.stdout).unwrap();
    let mut lines = inventory.lines();
    assert_eq!(
        lines.next(),
        Some(concat!("deburr ", env!("CARGO_PKG_VERSION")))
    );
    let mut expected_json = json_template.replace("{engine}", env!("CARGO_PKG_VERSION"));
    let mut expected_human = human_template.to_owned();
    for row in lines {
        let mut fields = row.split_whitespace();
        let id = fields.next().unwrap();
        let digest = fields.nth(1).unwrap().strip_prefix("sha256:").unwrap();
        assert_eq!(digest.len(), 64);
        assert!(
            digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        let token = format!("{{sha256:{id}}}");
        expected_json = expected_json.replace(&token, digest);
        expected_human = expected_human.replace(&token, digest);
    }
    let actual = request(cwd, &["home"], versions.clone(), &["--format", "json"]);
    assert_eq!(
        frame(&actual, 1),
        serde_json::from_str::<Value>(&expected_json).unwrap()
    );
    let actual = request(cwd, &["home"], versions, &[]);
    assert_eq!(actual.status.code(), Some(1));
    assert!(actual.stdout.is_empty());
    assert_eq!(String::from_utf8(actual.stderr).unwrap(), expected_human);
}

#[test]
fn exact_human_and_json_for_the_builtin_rule_catalogue() {
    let verified = json!({"helix":"25.07.1","tuicr":"0.30.0"});
    exact_reports(
        &fixtures(),
        verified,
        include_str!("expected/semantic.json.in"),
        include_str!("expected/semantic.txt.in"),
    );
    let tree = Tree::new();
    tree.put(CONFIG, [0xff]);
    tree.put(LANGUAGES, "x = [");
    tree.put(
        TUICR,
        include_bytes!("fixtures/home/.config/tuicr/config.toml"),
    );
    exact_reports(
        &tree.0,
        json!({"helix":"25.07.1","tuicr":"0.9"}),
        include_str!("expected/edges.json.in"),
        include_str!("expected/edges.txt.in"),
    );
}

#[test]
fn explain_identifies_a_reported_rule_and_rejects_an_unallocated_code() {
    let out = run(&fixtures(), &["explain", "DBR-S001"], b"");
    assert!(out.status.success() && out.stderr.is_empty());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("DBR-S001 (syntax-error)\n"));
    assert!(text.contains("duplicate"));
    failed(&run(&fixtures(), &["explain", "DBR-S002"], b""));
}

#[test]
fn untrusted_messages_cannot_control_the_terminal() {
    let tree = Tree::new();
    tree.put(CONFIG, "\"\\u001b[31mtrick\\nreprint\" = 1\n");
    let out = request(&tree.0, &[CONFIG], json!({"helix":"25.07.1"}), &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(!text.contains('\u{1b}') && !text.contains("trick\nreprint"));
    assert!(text.contains("DBR-K001"));
}

#[test]
fn oversize_or_special_input_is_an_incomplete_run_not_a_truncated_report() {
    let tree = Tree::new();
    tree.put(CONFIG, "");
    let file = fs::File::options()
        .write(true)
        .open(tree.0.join(CONFIG))
        .unwrap();
    file.set_len(u64::from(u32::MAX) + 1).unwrap();
    failed(&request(
        &tree.0,
        &[CONFIG],
        json!({}),
        &["--format", "json"],
    ));
    failed(&request(
        &tree.0,
        &["/dev/null"],
        json!({}),
        &["--format", "json"],
    ));
}
