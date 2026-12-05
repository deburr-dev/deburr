//! Borrowed views let author TOML and compiled JSON enter exactly the same decoder.
use std::collections::BTreeMap;

use deburr_kernel::{span::Span, version::Version};
use deburr_syntax::{Kind, Node, Tree};
use serde_json::Value;

use crate::{Literal, PackError};

pub(crate) type Result<T, E = PackError> = std::result::Result<T, E>;
#[derive(Clone, Copy)]
pub(crate) enum Input<'a> {
    Toml(&'a Tree, &'a Node),
    Json(&'a Value),
}

impl<'a> Input<'a> {
    pub fn span(self) -> Option<Span> {
        match self {
            Self::Toml(_, n) => Some(n.span),
            Self::Json(_) => None,
        }
    }
    pub fn key_error(self, message: impl Into<String>) -> PackError {
        let span = match self {
            Self::Toml(_, n) => n.entry.as_ref().map(|e| e.key_span).or(Some(n.span)),
            Self::Json(_) => None,
        };
        PackError {
            span,
            message: message.into(),
        }
    }
    pub fn error(self, message: impl Into<String>) -> PackError {
        PackError {
            span: self.span(),
            message: message.into(),
        }
    }
    pub fn object(self) -> Result<Object<'a>> {
        let fields = match self {
            Self::Toml(
                t,
                Node {
                    kind: Kind::Table { entries, .. },
                    ..
                },
            ) => entries
                .iter()
                .map(|id| {
                    let node = t
                        .node(*id)
                        .ok_or_else(|| self.error("missing table entry"))?;
                    let entry = node
                        .entry
                        .as_ref()
                        .ok_or_else(|| self.error("missing table key"))?;
                    Ok((entry.key.as_str(), Self::Toml(t, node)))
                })
                .collect::<Result<_>>()?,
            Self::Json(Value::Object(o)) => {
                o.iter().map(|(k, v)| (k.as_str(), Self::Json(v))).collect()
            }
            Self::Toml(..) | Self::Json(_) => return Err(self.error("expected a table")),
        };
        Ok(Object {
            input: self,
            fields,
        })
    }
    pub fn list(self) -> Result<Vec<Self>> {
        match self {
            Self::Toml(
                t,
                Node {
                    kind: Kind::Array(items),
                    ..
                },
            ) => items
                .iter()
                .map(|id| {
                    t.node(*id)
                        .map(|n| Self::Toml(t, n))
                        .ok_or_else(|| self.error("missing array item"))
                })
                .collect(),
            Self::Json(Value::Array(items)) => Ok(items.iter().map(Self::Json).collect()),
            Self::Toml(..) | Self::Json(_) => Err(self.error("expected an array")),
        }
    }
    pub fn as_str(self) -> Option<&'a str> {
        match self {
            Self::Toml(
                _,
                Node {
                    kind: Kind::Str(s), ..
                },
            ) => Some(s),
            Self::Json(Value::String(s)) => Some(s),
            Self::Toml(..) | Self::Json(_) => None,
        }
    }
    pub fn str(self) -> Result<&'a str> {
        self.as_str().ok_or_else(|| self.error("expected a string"))
    }
    pub fn text(self) -> Result<String> {
        let s = self.str()?;
        if s.is_empty() {
            return Err(self.error("expected nonempty text"));
        }
        Ok(s.to_owned())
    }
    pub fn bool(self) -> Result<bool> {
        match self {
            Self::Toml(
                _,
                Node {
                    kind: Kind::Bool(b),
                    ..
                },
            )
            | Self::Json(Value::Bool(b)) => Ok(*b),
            Self::Toml(..) | Self::Json(_) => Err(self.error("expected a boolean")),
        }
    }
    pub fn int(self) -> Result<i64> {
        match self {
            Self::Toml(
                _,
                Node {
                    kind: Kind::Int(i), ..
                },
            ) => i64::try_from(*i).ok(),
            Self::Json(v) => v.as_i64(),
            Self::Toml(..) => None,
        }
        .ok_or_else(|| self.error("expected a signed 64-bit integer"))
    }
    pub fn literal(self) -> Result<Literal> {
        match self {
            Self::Toml(
                _,
                Node {
                    kind: Kind::Str(s), ..
                },
            ) => Ok(Literal::String(s.to_string())),
            Self::Json(Value::String(s)) => Ok(Literal::String(s.clone())),
            Self::Toml(
                _,
                Node {
                    kind: Kind::Bool(b),
                    ..
                },
            )
            | Self::Json(Value::Bool(b)) => Ok(Literal::Bool(*b)),
            Self::Toml(..) | Self::Json(_) => self.int().map(Literal::Int),
        }
    }
    pub fn version(self) -> Result<Version> {
        Version::parse(self.str()?.as_bytes())
            .ok_or_else(|| self.error("invalid numeric dotted version"))
    }
    pub fn token<T>(self, parse: fn(&str) -> Option<T>, name: &str) -> Result<T> {
        parse(self.str()?).ok_or_else(|| self.error(format!("unsupported {name}")))
    }
}
pub(crate) struct Object<'a> {
    pub input: Input<'a>,
    pub fields: BTreeMap<&'a str, Input<'a>>,
}
impl<'a> Object<'a> {
    pub fn take(&mut self, name: &str) -> Option<Input<'a>> {
        self.fields.remove(name)
    }
    pub fn need(&mut self, name: &str) -> Result<Input<'a>> {
        self.take(name)
            .ok_or_else(|| self.input.error(format!("missing required member {name}")))
    }
    pub fn done(self) -> Result<()> {
        if let Some((name, v)) = self.fields.into_iter().next() {
            return Err(v.key_error(format!("unexpected member {name}")));
        }
        Ok(())
    }
}
