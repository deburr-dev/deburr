use deburr_cli::{Command, decode_plan, parse};
use serde_json::{Value, json};

fn row() -> Value {
    json!({"destination":"~/.bashrc","action":"install","mode":"link","kind":"file","source":"home/.bashrc","tool":null,"takes_over":false,"unprobed":false})
}
fn envelope() -> Value {
    json!({"diagnostics":[],"plan":{"format":1,"environment":"default","new_generation":true,"pending":false,"nothing":false,"hooks":["fonts"],"unprobed":[],"destinations":[row()]}})
}
fn warning() -> Value {
    json!({"code":"W0131","severity":"warning","message":"do-not-echo-this","file":null,"start":null,"end":null,"line":null,"column":null,"notes":[],"help":null})
}
fn rows(value: &Value) -> Result<Vec<deburr_engine::PlanRow>, String> {
    decode_plan(
        serde_json::to_vec(value).unwrap().as_slice(),
        Some("default"),
    )
}
fn with_row(updates: Value) -> Value {
    let mut v = envelope();
    let Value::Object(map) = updates else {
        panic!("row updates must be an object");
    };
    v["plan"]["destinations"][0]
        .as_object_mut()
        .unwrap()
        .extend(map);
    v
}

#[test]
fn projection_keeps_only_full_workspace_sources_and_ignores_ordinary_warnings() {
    for (updates, expected) in [
        (json!({"action":"nothing"}), Some("home/.bashrc")),
        (
            json!({"kind":"executable","action":"drift","mode":"copy","source":"conf/é"}),
            Some("conf/é"),
        ),
        (
            json!({"action":"displace","takes_over":true}),
            Some("home/.bashrc"),
        ),
        (json!({"kind":"symlink","mode":"copy"}), None),
        (json!({"kind":"executable","mode":"block"}), None),
        (json!({"kind":"tool","tool":"python","source":""}), None),
        (
            json!({"kind":"tool","tool":"python","source":"bin/**/python?"}),
            None,
        ),
        (
            json!({"kind":null,"source":null,"action":"nothing","mode":"block"}),
            None,
        ),
        (
            json!({"kind":null,"source":null,"action":"unrestored"}),
            None,
        ),
    ] {
        let mut v = with_row(updates);
        v["diagnostics"] = json!([warning()]);
        v["future"] = json!([{"nested":[true,false,null,"s",1,-1,2.3]}]);
        v["plan"]["future"] = json!(1);
        v["plan"]["destinations"][0]["future"] = json!(false);
        let result = rows(&v).unwrap();
        let [entry] = result.as_slice() else {
            panic!("expected one destination");
        };
        assert_eq!(entry.destination(), "~/.bashrc");
        match entry {
            deburr_engine::PlanRow::File { source, .. } => {
                assert_eq!(Some(source.as_str()), expected)
            }
            deburr_engine::PlanRow::Skip(_) => assert_eq!(expected, None),
        }
    }
}

#[test]
fn every_v1_member_is_required_even_when_its_value_is_null() {
    let mut frame = envelope();
    frame["diagnostics"] = json!([warning()]);
    for pointer in ["", "/plan", "/plan/destinations/0", "/diagnostics/0"] {
        let members = frame.pointer(pointer).unwrap().as_object().unwrap();
        for key in members.keys() {
            let mut v = frame.clone();
            v.pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(rows(&v).is_err(), "missing {pointer}/{key}");
        }
        let mut v = frame.clone();
        *v.pointer_mut(pointer).unwrap() = json!(members.values().collect::<Vec<_>>());
        assert!(rows(&v).is_err(), "array instead of object at {pointer}");
    }
}

#[test]
fn invalid_utf8_trailing_data_and_duplicate_members_anywhere_refuse_the_frame() {
    let text = envelope().to_string();
    for frame in [
        format!("{text} {{}}"),
        text.replace("\"plan\":", "\"plan\":null,\"plan\":"),
        text.replace("\"mode\":", "\"mode\":\"link\",\"mode\":"),
        text.replace(
            "\"environment\":",
            "\"future\":null,\"future\":null,\"environment\":",
        ),
        text.replace(
            "\"diagnostics\":",
            r#""future":[{"x":1,"\u0078":null}],"diagnostics":"#,
        ),
    ] {
        assert!(decode_plan(frame.as_bytes(), None).is_err());
    }
    let mut bytes = text.into_bytes();
    let at = bytes.iter().position(|b| *b == b'~').unwrap();
    bytes[at] = 0xff;
    assert!(decode_plan(bytes.as_slice(), None).is_err());
}

#[test]
fn contradictory_or_unknown_deployment_semantics_never_become_checkable_inputs() {
    for updates in [
        json!({"action":"restore"}),
        json!({"action":"replace"}),
        json!({"action":"displace"}),
        json!({"takes_over":true}),
        json!({"kind":null,"source":null,"action":"install"}),
        json!({"kind":null,"source":"x","action":"remove"}),
        json!({"kind":"tool","tool":null}),
        json!({"kind":"tool","tool":"git","mode":"copy"}),
        json!({"kind":"symlink","mode":"block"}),
        json!({"kind":"file","tool":"git"}),
        json!({"source":null}),
        json!({"mode":"unknown"}),
        json!({"kind":"directory"}),
        json!({"unprobed":1}),
        json!({"unprobed":true}),
    ] {
        assert!(rows(&with_row(updates.clone())).is_err(), "{updates}");
    }
    let mut dup = envelope();
    dup["plan"]["destinations"]
        .as_array_mut()
        .unwrap()
        .push(row());
    assert!(rows(&dup).is_err());
}

#[test]
fn malformed_paths_are_rejected_even_for_excluded_or_unmatched_rows() {
    for bad in [
        "",
        "/tmp/source",
        "~",
        "~/other",
        "a//b",
        "a/./b",
        "a/b/",
        "../outside",
        "a/../b",
        "hi\0key",
        &"x".repeat(256),
    ] {
        for kind in ["file", "symlink", "tool"] {
            if bad.is_empty() && kind == "tool" {
                continue;
            }
            assert!(rows(&with_row(json!({"source":bad,"kind":kind,"tool":(kind=="tool").then_some("x"),"destination":"~/unmatched"}))).is_err(), "{kind} {bad:?}");
        }
    }
    for bad in [
        "~",
        "~/",
        "/",
        "relative",
        "~//key",
        "/not/../normalized",
        "~/file\0",
    ] {
        assert!(rows(&with_row(json!({"destination":bad}))).is_err());
    }
    let absolute = rows(&with_row(json!({"destination":"/elsewhere/.bashrc"}))).unwrap();
    assert_eq!(absolute[0].destination(), "/elsewhere/.bashrc");
}

#[test]
fn wrong_schema_environment_or_producer_diagnostics_refuse_without_repeating_text() {
    let mut v = envelope();
    assert!(decode_plan(v.to_string().as_bytes(), Some("work")).is_err());
    for bad in [json!(1.0), json!("1"), json!(2), Value::Null] {
        v["plan"]["format"] = bad;
        assert!(rows(&v).is_err());
    }
    let mut v = envelope();
    v["diagnostics"] = json!([warning()]);
    for (key, value) in [
        ("severity", json!("error")),
        ("code", json!("E0501")),
        ("file", json!("file")),
        ("notes", json!("do-not-echo-this")),
    ] {
        let mut copy = v.clone();
        copy["diagnostics"][0][key] = value;
        let why = rows(&copy).expect_err("expected refusal");
        assert!(!why.contains("do-not-echo-this"));
    }
}

#[test]
fn request_and_plan_are_distinct_protocols_and_workspace_root_is_mandatory() {
    let plan = envelope().to_string();
    let parse_check = |flags: &str, bytes: &[u8]| {
        parse(flags.split_whitespace().map(str::to_owned).collect(), bytes)
    };
    let req = br#"{"schema":"deburr.request/v1","paths":["."]}"#;
    for bad in [
        "check --layout gripsack=",
        "check --layout gripsack root",
        "check --gripsack-plan file root",
        "check --gripsack-plan - --layout home=root root",
        "check --layout gripsack --gripsack-plan -",
        "check --layout gripsack --gripsack-plan - root other",
        "check --layout gripsack --gripsack-plan - --gripsack-plan file root",
        "check --layout gripsack --request -",
        "check --request - --gripsack-plan named",
        "check --layout live --layout gripsack --gripsack-plan - root",
    ] {
        assert!(parse_check(bad, req).is_err(), "{bad}");
    }
    assert!(parse_check("check --request -", plan.as_bytes()).is_err());
    assert!(
        parse_check(
            "check --request -",
            br#"{"schema":"deburr.request/v1","paths":["."],"plan":{}}"#
        )
        .is_err()
    );
    for (layout, env) in [("gripsack", None), ("gripsack=work", Some("work"))] {
        let Command::Check(args) = parse_check(
            &format!("check --gripsack-plan=- --tool-version x=1 --layout={layout} -- root"),
            b"not consumed",
        )
        .unwrap() else {
            panic!("expected check");
        };
        let input = args.plan.unwrap();
        assert_eq!(
            (input.file.as_str(), input.environment.as_deref()),
            ("-", env)
        );
        assert_eq!(args.paths, ["root"]);
        assert_eq!(args.versions["x"], "1");
    }
}
