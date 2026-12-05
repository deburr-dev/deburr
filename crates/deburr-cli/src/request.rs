use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor, value::MapAccessDeserializer};
use std::{collections::BTreeMap, fmt, io::Read, marker::PhantomData};

/// Accepted members of deburr.request/v1. Omission is not the JSON value null.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestV1 {
    schema: String,
    pub paths: Vec<String>,
    #[serde(default, deserialize_with = "home_layout")]
    pub layout: Option<Home>,
    #[serde(default, deserialize_with = "unique_versions")]
    pub tool_versions: BTreeMap<String, String>,
    // No probe adapter is enabled in this release, even when permission is granted.
    #[serde(default, rename = "probe")]
    _probe: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Home {
    pub home: String,
}

// A derived struct also accepts a positional JSON array. The wire format never does.
fn object<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }
        fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Object(PhantomData))
}

fn home_layout<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Home>, D::Error> {
    object(d).map(Some)
}

fn unique_versions<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
    struct Versions;
    impl<'de> Visitor<'de> for Versions {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a map of tool ids to version strings")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut versions = BTreeMap::new();
            while let Some((id, version)) = map.next_entry()? {
                if versions.insert(id, version).is_some() {
                    return Err(de::Error::custom("duplicate tool id"));
                }
            }
            Ok(versions)
        }
    }
    d.deserialize_map(Versions)
}

pub fn decode(reader: impl Read) -> Result<RequestV1, String> {
    let mut decoder = serde_json::Deserializer::from_reader(reader);
    // Do not quote arbitrary stdin on stderr, including malformed values and member names.
    let reason = |e: serde_json::Error| {
        format!(
            "invalid request object at line {}, column {}",
            e.line(),
            e.column()
        )
    };
    let request: RequestV1 = object(&mut decoder).map_err(reason)?;
    decoder.end().map_err(reason)?;
    if request.schema != "deburr.request/v1" {
        return Err("unsupported request schema (expected deburr.request/v1)".into());
    }
    if request.paths.is_empty() || request.paths.iter().any(String::is_empty) {
        return Err("request paths must be a nonempty array of nonempty paths".into());
    }
    if request
        .layout
        .as_ref()
        .is_some_and(|layout| layout.home.is_empty())
    {
        return Err("layout home must not be empty".into());
    }
    Ok(request)
}
