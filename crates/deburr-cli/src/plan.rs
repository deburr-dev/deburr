//! Reader for Gripsack `plan --json` format 1. Deployment metadata is data, never authority.
use deburr_engine::{LayoutSkip, PlanRow};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::{
    collections::BTreeSet,
    fmt,
    io::{BufReader, Read},
};

/// Serde rejects duplicate declared fields. For additive fields, flatten into this visitor
/// rather than a JSON map (last key wins) or IgnoredAny (does not inspect nested keys).
struct Extra;

impl<'de> Visitor<'de> for Extra {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON with unique object keys")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self, M::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate member"));
            }
            map.next_value::<Extra>()?;
        }
        Ok(Self)
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self, S::Error> {
        while seq.next_element::<Extra>()?.is_some() {}
        Ok(Self)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Self, E> {
        Ok(Self)
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self, E> {
        Ok(Self)
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<Self, E> {
        Ok(Self)
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self, E> {
        Ok(Self)
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self, E> {
        Ok(Self)
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self, E> {
        Ok(Self)
    }
}
impl<'de> Deserialize<'de> for Extra {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Self)
    }
}

#[derive(Deserialize)]
struct Envelope {
    plan: Plan,
    diagnostics: Vec<Diagnostic>,
    #[serde(flatten)]
    _extra: Extra,
}

#[derive(Deserialize)]
struct Plan {
    format: u64,
    environment: String,
    new_generation: bool,
    pending: bool,
    nothing: bool,
    hooks: Vec<String>,
    unprobed: Vec<String>,
    destinations: Vec<Row>,
    #[serde(flatten)]
    _extra: Extra,
}

// `deserialize_with` on nullable fields requires their presence (unlike plain Option).
#[derive(Deserialize)]
struct Diagnostic {
    code: String,
    severity: String,
    #[serde(rename = "message")]
    _message: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    file: Option<String>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    start: Option<u32>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    end: Option<u32>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    line: Option<u32>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    column: Option<u32>,
    #[serde(rename = "notes")]
    _notes: Vec<String>,
    #[serde(rename = "help", deserialize_with = "Deserialize::deserialize")]
    _help: Option<String>,
    #[serde(flatten)]
    _extra: Extra,
}

impl Diagnostic {
    fn check(&self) -> Result<(), &'static str> {
        if self.severity == "error" {
            return Err("Gripsack reported a producer error");
        }
        if self.severity != "warning"
            || !self
                .code
                .strip_prefix('W')
                .is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("invalid Gripsack diagnostic");
        }
        match (&self.file, self.start, self.end, self.line, self.column) {
            (None, None, None, None, None) => Ok(()),
            (Some(_), Some(start), Some(end), Some(1..), Some(1..)) if start <= end => Ok(()),
            _ => Err("inconsistent Gripsack diagnostic location"),
        }
    }
}

#[derive(Deserialize)]
struct Row {
    destination: String,
    action: String,
    mode: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    kind: Option<String>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    source: Option<String>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    tool: Option<String>,
    takes_over: bool,
    unprobed: bool,
    #[serde(flatten)]
    _extra: Extra,
}

// Tool, environment and hook names share this upstream grammar; `default` is the
// producer's spelling of the unnamed environment, and is valid in a plan.
pub(super) fn valid_name(s: &str) -> bool {
    let alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    s.len() <= 64
        && s.bytes().next().is_some_and(alnum)
        && s.bytes()
            .all(|b| alnum(b) || matches!(b, b'.' | b'_' | b'+' | b'-'))
}

fn components(s: &str) -> bool {
    s.split('/')
        .all(|c| !matches!(c, "" | "." | "..") && c.len() <= 255 && !c.contains('\0'))
}

fn relative(s: &str) -> bool {
    s != "~" && !s.starts_with("~/") && components(s)
}

impl Row {
    fn project(self) -> Result<PlanRow, &'static str> {
        if !self
            .destination
            .strip_prefix("~/")
            .or_else(|| self.destination.strip_prefix('/'))
            .is_some_and(components)
        {
            return Err("invalid Gripsack destination path");
        }
        if self.takes_over != (self.action == "displace")
            || !match self.kind {
                Some(_) => matches!(
                    self.action.as_str(),
                    "nothing" | "install" | "displace" | "drift"
                ),
                None => matches!(
                    self.action.as_str(),
                    "nothing" | "remove" | "restore" | "unrestored"
                ),
            }
        {
            return Err("inconsistent Gripsack destination action");
        }
        let skip_reason = match (
            self.kind.as_deref(),
            self.source,
            self.tool.as_deref(),
            self.mode.as_str(),
        ) {
            (None, None, None, "link" | "copy" | "block") => "current generation only",
            (Some("tool"), Some(s), Some(t), "link")
                if valid_name(t) && (s.is_empty() || relative(&s)) =>
            {
                "tool tree"
            }
            (Some("file" | "executable" | "symlink"), Some(s), None, _) if !relative(&s) => {
                return Err("invalid Gripsack workspace source path");
            }
            (Some("symlink"), Some(_), None, "link" | "copy") => "symlink source",
            (Some("file" | "executable"), Some(_), None, "block") => "block fragment",
            (Some("file" | "executable"), Some(source), None, "link" | "copy") => {
                return Ok(PlanRow::File {
                    destination: self.destination,
                    source,
                });
            }
            _ => return Err("inconsistent or unsupported Gripsack destination row"),
        };
        Ok(PlanRow::Skip(LayoutSkip {
            destination: self.destination,
            reason: skip_reason,
        }))
    }
}

/// Decode exactly one successful plan through EOF. Never quote any part of an
/// untrusted producer diagnostic (or a serde error containing its input).
pub fn decode_plan(reader: impl Read, expected: Option<&str>) -> Result<Vec<PlanRow>, String> {
    let Envelope {
        plan, diagnostics, ..
    } = serde_json::from_reader(BufReader::new(reader)).map_err(|e| {
        format!(
            "invalid Gripsack plan object at line {}, column {}",
            e.line(),
            e.column()
        )
    })?;
    for diagnostic in diagnostics {
        diagnostic.check()?;
    }
    if plan.format != 1 {
        return Err("unsupported Gripsack plan format (expected 1)".into());
    }
    if !valid_name(&plan.environment) || expected.is_some_and(|e| e != plan.environment) {
        return Err("invalid or mismatched Gripsack environment".into());
    }
    if plan.hooks.iter().any(|h| !valid_name(h))
        || (plan.unprobed.is_empty() && plan.destinations.iter().any(|r| r.unprobed))
    {
        return Err("inconsistent Gripsack plan metadata".into());
    }
    let nothing = !plan.new_generation
        && !plan.pending
        && plan.hooks.is_empty()
        && plan
            .destinations
            .iter()
            .all(|r| r.action == "nothing" && !r.unprobed);
    if nothing != plan.nothing {
        return Err("inconsistent Gripsack plan summary".into());
    }
    let rows = plan
        .destinations
        .into_iter()
        .map(Row::project)
        .collect::<Result<Vec<_>, _>>()?;
    let mut seen = BTreeSet::new();
    if rows.iter().any(|r| !seen.insert(r.destination())) {
        return Err("duplicate Gripsack destination".into());
    }
    Ok(rows)
}
