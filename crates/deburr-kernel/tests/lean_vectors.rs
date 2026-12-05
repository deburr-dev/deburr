//! Replays `proofs/vectors/kernel.txt` (generated from the Lean definitions by `lake exe vectors`)
//! against the Rust kernel. A mismatch means the Rust code no longer implements the specification
//! that the Lean theorems are about. Every op in the file must be known: an unknown op fails.

use deburr_kernel::admit::{self, Admitted, Candidate, Digest, Trust};
use deburr_kernel::exit::exit_status;
use deburr_kernel::order::{Key, sort_keys};
use deburr_kernel::position::{ColumnUnit, LineIndex};
use deburr_kernel::span::Span;
use deburr_kernel::suggest::{bounded_distance, suggest};
use deburr_kernel::verdict::{self, Hit, Kind, Level, Sev, Supp};
use deburr_kernel::version::{Standing, Version, standing};
use std::collections::BTreeMap;

fn vectors() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../proofs/vectors/kernel.txt"
    );
    std::fs::read_to_string(path).expect("proofs/vectors/kernel.txt (run `lake exe vectors`)")
}

fn nums(s: &str) -> Vec<u64> {
    if s == "-" {
        Vec::new()
    } else {
        s.split(',').map(|x| x.parse().expect("number")).collect()
    }
}

fn bytes(s: &str) -> Vec<u8> {
    nums(s)
        .into_iter()
        .map(|n| u8::try_from(n).expect("byte"))
        .collect()
}

fn u(s: &str) -> u32 {
    s.parse().expect("u32")
}

fn b(s: &str) -> bool {
    s == "1"
}

fn flag(v: bool) -> String {
    if v { "1" } else { "0" }.to_owned()
}

fn unit(s: &str) -> ColumnUnit {
    match s {
        "bytes" => ColumnUnit::Bytes,
        "scalars" => ColumnUnit::Scalars,
        "utf16" => ColumnUnit::Utf16,
        other => panic!("unit {other}"),
    }
}

fn vstr(s: &str) -> Vec<u8> {
    if s == "_" {
        Vec::new()
    } else {
        s.as_bytes().to_vec()
    }
}

fn show_version(v: &Option<Version>) -> String {
    v.as_ref().map_or("none".to_owned(), |v| {
        v.components()
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",")
    })
}

fn kind(s: &str) -> Kind {
    match s {
        "unknown_key" => Kind::UnknownKey,
        "unknown_section" => Kind::UnknownSection,
        "wrong_type" => Kind::WrongType,
        "bad_value" => Kind::BadValue,
        "needs_newer" => Kind::NeedsNewer,
        "removed" => Kind::Removed,
        "deprecated" => Kind::Deprecated,
        "syntax" => Kind::Syntax,
        "duplicate_key" => Kind::DuplicateKey,
        other => panic!("kind {other}"),
    }
}

fn st(s: &str) -> Standing {
    match s {
        "verified" => Standing::Verified,
        "newer" => Standing::Newer,
        "older" => Standing::Older,
        "assumed" => Standing::Assumed,
        other => panic!("standing {other}"),
    }
}

fn sev(s: &str) -> Sev {
    match s {
        "info" => Sev::Info,
        "warning" => Sev::Warning,
        "error" => Sev::Error,
        other => panic!("sev {other}"),
    }
}

fn show_sev(s: Option<Sev>) -> String {
    match s {
        None => "none",
        Some(Sev::Info) => "info",
        Some(Sev::Warning) => "warning",
        Some(Sev::Error) => "error",
    }
    .to_owned()
}

fn level(s: &str) -> Option<Level> {
    match s {
        "-" => None,
        "off" => Some(Level::Off),
        other => Some(Level::At(sev(other))),
    }
}

fn span(a: &str, e: &str) -> Span {
    Span::new(u(a), u(e)).expect("well-formed span in vectors")
}

fn sups(s: &str) -> Vec<Supp> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',')
        .map(|x| {
            let p: Vec<&str> = x.split(':').collect();
            Supp {
                code: u(p[0]),
                target: span(p[1], p[2]),
            }
        })
        .collect()
}

fn hits(s: &str) -> Vec<Hit> {
    sups(s)
        .into_iter()
        .map(|s| Hit {
            code: s.code,
            span: s.target,
        })
        .collect()
}

fn keys(s: &str) -> Vec<Key> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',')
        .map(|k| {
            let p: Vec<u32> = k.split('.').map(u).collect();
            Key {
                file: p[0],
                start: p[1],
                end: p[2],
                code: p[3],
                message: u64::from(p[4]).to_be_bytes().to_vec(),
            }
        })
        .collect()
}

fn show_keys(k: &[Key]) -> String {
    if k.is_empty() {
        return "-".to_owned();
    }
    k.iter()
        .map(|k| {
            let m = u64::from_be_bytes(k.message.clone().try_into().expect("8 bytes"));
            format!("{}.{}.{}.{}.{}", k.file, k.start, k.end, k.code, m)
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn digest(n: u32) -> Digest {
    let mut d = [0u8; 32];
    d[28..].copy_from_slice(&n.to_be_bytes());
    Digest(d)
}

fn pairs(s: &str) -> Vec<(Vec<u8>, Digest)> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',')
        .map(|x| {
            let (a, d) = x.split_once(':').expect("pair");
            (a.as_bytes().to_vec(), digest(u(d)))
        })
        .collect()
}

fn verdict_name(v: admit::Verdict) -> &'static str {
    match v {
        admit::Verdict::AdmittedByPin => "admitted-by-pin",
        admit::Verdict::AdmittedByApproval => "admitted-by-approval",
        admit::Verdict::RefusedFormat => "refused-format",
        admit::Verdict::RefusedEngine => "refused-engine",
        admit::Verdict::RefusedPinMismatch => "refused-pin-mismatch",
        admit::Verdict::NeedsApproval => "needs-approval",
    }
}

fn adm(s: &str) -> Admitted {
    let p: Vec<u32> = s.split('.').map(u).collect();
    Admitted {
        is_local: p[0] == 1,
        revision: p[1],
        digest: digest(p[2]),
    }
}

fn show_adm(a: &Admitted) -> String {
    let d = u32::from_be_bytes(a.digest.0[28..].try_into().expect("4 bytes"));
    format!("{}.{}.{}", u8::from(a.is_local), a.revision, d)
}

fn text_key(s: &str) -> &str {
    if s == "_" { "" } else { s }
}

fn run(op: &str, args: &[&str]) -> String {
    match op {
        "pos" => {
            let text = bytes(args[1]);
            let index = LineIndex::new(&text).expect("small text");
            let p = index.locate(&text, u(args[2]), unit(args[0]));
            format!("{} {}", p.line, p.column)
        }
        "offset" => {
            let text = bytes(args[0]);
            let index = LineIndex::new(&text).expect("small text");
            let len = u32::try_from(text.len()).unwrap();
            index.offset(len, u(args[1]), u(args[2])).to_string()
        }
        "hull" => {
            let h = span(args[0], args[1]).hull(span(args[2], args[3]));
            format!("{} {}", h.start(), h.end())
        }
        "contains" => flag(span(args[0], args[1]).contains(span(args[2], args[3]))),
        "parse" => show_version(&Version::parse(&vstr(args[0]))),
        "vle" | "since_unmet" | "removed_by" => {
            let (x, y) = (
                Version::parse(&vstr(args[0])).unwrap(),
                Version::parse(&vstr(args[1])).unwrap(),
            );
            flag(match op {
                "vle" => x.le(&y),
                "since_unmet" => x.since_unmet(&y),
                _ => x.removed_by(&y),
            })
        }
        "standing" => {
            let v = if args[0] == "?" {
                None
            } else {
                Version::parse(&vstr(args[0]))
            };
            let (lo, hi) = (
                Version::parse(&vstr(args[1])).unwrap(),
                Version::parse(&vstr(args[2])).unwrap(),
            );
            match standing(v.as_ref(), &lo, &hi) {
                Standing::Verified => "verified",
                Standing::Newer => "newer",
                Standing::Older => "older",
                Standing::Assumed => "assumed",
            }
            .to_owned()
        }
        "verdict" => show_sev(Some(verdict::verdict(
            kind(args[0]),
            st(args[1]),
            sev(args[2]),
        ))),
        "judge" => show_sev(verdict::judge(
            b(args[0]),
            kind(args[1]),
            st(args[2]),
            sev(args[3]),
        )),
        "resolve" => show_sev(verdict::resolve(
            b(args[0]),
            sev(args[1]),
            level(args[2]),
            level(args[3]),
            level(args[4]),
        )),
        "exit" => {
            let findings: Vec<Sev> = if args[1] == "-" {
                Vec::new()
            } else {
                args[1].split(',').map(sev).collect()
            };
            exit_status(sev(args[0]), &findings, b(args[2])).to_string()
        }
        "unused" => {
            let idx = verdict::unused(&sups(args[0]), &hits(args[1]));
            if idx.is_empty() {
                "-".to_owned()
            } else {
                idx.iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            }
        }
        "suppressed" => flag(verdict::suppressed(&sups(args[0]), &hits(args[1])[0])),
        "sort" => show_keys(&sort_keys(keys(args[0]))),
        "admit" => {
            let trust = Trust {
                pins: pairs(args[0]),
                approvals: pairs(args[1]),
            };
            let c = Candidate {
                id: args[2].as_bytes().to_vec(),
                digest: digest(u(args[3])),
                format_ok: b(args[4]),
                engine_ok: b(args[5]),
            };
            verdict_name(admit::admit(&trust, &c)).to_owned()
        }
        "select" => {
            let l: Vec<Admitted> = if args[0] == "-" {
                Vec::new()
            } else {
                args[0].split(',').map(adm).collect()
            };
            admit::select(&l).map_or("none".to_owned(), |a| show_adm(&a))
        }
        "distance" => bounded_distance(
            text_key(args[0]),
            text_key(args[1]),
            args[2].parse().expect("limit"),
        )
        .map_or_else(|| "none".to_owned(), |d| d.to_string()),
        "suggest" => {
            let candidates = if args[1] == "-" {
                Vec::new()
            } else {
                args[1].split(',').map(text_key).collect()
            };
            match suggest(
                text_key(args[0]),
                &candidates,
                args[2].parse().expect("limit"),
            ) {
                Some("") => "_",
                Some(s) => s,
                None => "none",
            }
            .to_owned()
        }
        other => panic!("unknown vector op {other}"),
    }
}

#[test]
fn rust_kernel_agrees_with_lean_on_every_vector() {
    let text = vectors();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut failures = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (lhs, want) = line.split_once(" => ").expect("`=>` in vector line");
        let mut it = lhs.split(' ');
        let op = it.next().unwrap();
        let args: Vec<&str> = it.collect();
        let got = run(op, &args);
        *counts.entry(op.to_owned()).or_default() += 1;
        if got != want {
            failures.push(format!("line {}: {line}\n    rust says: {got}", n + 1));
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches, first:\n{}",
        failures.len(),
        failures[..failures.len().min(5)].join("\n")
    );
    for op in [
        "pos",
        "offset",
        "hull",
        "contains",
        "parse",
        "vle",
        "since_unmet",
        "removed_by",
        "standing",
        "verdict",
        "judge",
        "resolve",
        "exit",
        "unused",
        "suppressed",
        "sort",
        "admit",
        "select",
        "distance",
        "suggest",
    ] {
        assert!(
            counts.get(op).copied().unwrap_or(0) > 0,
            "no vectors for {op}"
        );
    }
}

#[test]
fn version_prefix_consumes_one_byte_before_the_lean_parse_cases() {
    let text = vectors();
    for case in text.lines().filter_map(|line| line.strip_prefix("parse ")) {
        let (input, expected) = case.split_once(" => ").expect("parse vector");
        let input = vstr(input);
        // The specification removes exactly one prefix, not every leading v/V.
        let expected = if matches!(input.first(), Some(b'v' | b'V')) {
            "none"
        } else {
            expected
        };
        for prefix in [b'v', b'V'] {
            let prefixed = [&[prefix], input.as_slice()].concat();
            let got = show_version(&Version::parse(&prefixed));
            assert_eq!(got, expected, "{prefixed:?}");
        }
    }
}
