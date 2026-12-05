use std::collections::BTreeMap;
use std::fmt;

use deburr_kernel::{
    admit::{Admitted, Digest},
    span::Span,
    version::Version,
};
use deburr_syntax::Format;

/// Refusal is atomic. TOML refusals point into the original author text; a compiled
/// artifact has no author spans and must never be presented as if it did.
#[derive(Debug, PartialEq, Eq)]
pub struct PackError {
    pub span: Option<Span>,
    pub message: String,
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for PackError {}

/// Output of authoring; not an admitted pack and cannot be passed to the engine walk.
#[derive(Debug)]
pub struct CompiledPack(pub(crate) Vec<u8>);
impl CompiledPack {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    /// Identity of the compiled rules, not a pin for the author TOML.
    pub fn digest(&self) -> Digest {
        crate::compiler::digest(self.bytes())
    }
    pub fn sha256(&self) -> String {
        hex(self.digest())
    }
}

fn hex(digest: Digest) -> String {
    let mut s = String::with_capacity(64);
    for byte in digest.0 {
        crate::canonical::hex_byte(&mut s, u32::from(byte));
    }
    s
}

/// Available to the walk only after the embedded compatibility and identity checks.
#[derive(Debug)]
pub struct Pack {
    pub(crate) manifest: Manifest,
    pub(crate) admitted: Admitted,
}
impl Pack {
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn digest(&self) -> Digest {
        self.admitted.digest
    }
    pub fn sha256(&self) -> String {
        hex(self.digest())
    }
    pub fn admission(&self) -> Admitted {
        self.admitted
    }
}

#[derive(Debug)]
pub struct Manifest {
    pub id: String,
    pub revision: u32,
    pub engine_min: Version,
    pub tool: Tool,
    pub coverage: Coverage,
    pub source: BTreeMap<String, Source>,
    pub file: BTreeMap<String, File>,
}
#[derive(Debug)]
pub struct Tool {
    pub upstream: String,
    pub versioning: Versioning,
    pub on_unknown: OnUnknown,
    pub probe: Option<Probe>,
}
#[derive(Debug)]
pub struct Probe {
    pub bin: String,
    pub args: String,
}
#[derive(Debug)]
pub struct Coverage {
    pub verified: [Version; 2],
    pub evidence: Evidence,
}
#[derive(Debug)]
pub struct Source {
    pub kind: SourceKind,
    pub rev: String,
    pub watch: Vec<String>,
}
#[derive(Debug)]
pub struct File {
    pub format: Format,
    pub patterns: Vec<String>,
    pub root: Schema,
}

macro_rules! tokens {
    ($name:ident { $($variant:ident = $token:literal),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub(crate) fn parse(token: &str) -> Option<Self> {
                match token { $($token => Some(Self::$variant),)+ _ => None }
            }
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $token),+ }
            }
        }
    }
}
tokens!(Versioning { Semver = "semver", Calver = "calver", Numeric = "numeric" });
tokens!(OnUnknown { Ignores = "ignores", Warns = "warns", Rejects = "rejects" });
tokens!(Evidence { Reviewed = "reviewed", Oracle = "oracle", Derived = "derived" });
tokens!(SourceKind { Docs = "docs", Source = "source", Schema = "schema" });

#[derive(Debug)]
pub struct Schema {
    pub kind: SchemaKind,
    pub src: Option<String>,
    pub since: Option<Version>,
    pub removed: Option<Version>,
    pub deprecated: Option<Deprecation>,
    pub doc: Option<String>,
    pub secret: bool,
}
impl Schema {
    pub(crate) fn bare(kind: SchemaKind) -> Self {
        Self {
            kind,
            src: None,
            since: None,
            removed: None,
            deprecated: None,
            doc: None,
            secret: false,
        }
    }
}
#[derive(Debug)]
pub struct Deprecation {
    pub since: Version,
    pub replacement: Option<Vec<String>>,
    pub note: Option<String>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Literal {
    Bool(bool),
    Int(i64),
    String(String),
}
#[derive(Debug)]
pub enum SchemaKind {
    Bool,
    Int {
        min: Option<i64>,
        max: Option<i64>,
    },
    Float,
    String,
    Datetime,
    Null,
    Table {
        keys: BTreeMap<String, Schema>,
        each: Option<Box<Schema>>,
    },
    Free,
    Item(Box<Schema>),
    Enum(Vec<Literal>),
    Any(Vec<Schema>),
}
