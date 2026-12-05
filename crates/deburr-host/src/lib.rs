//! The read-only adapters. Pack compilation is a build step, never a `check` effect.
mod filesystem;
mod workspace;
pub use filesystem::Filesystem;
pub use workspace::{Workspace, open_plan_file};

use deburr_engine::PackSource;
use deburr_kernel::version::Version;
use deburr_model::{Pack, load_embedded};

const EMBEDDED: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/builtins.rs"));

pub struct Embedded(Vec<Pack>);

impl Embedded {
    pub fn load() -> Result<Self, String> {
        let engine = Version::parse(env!("CARGO_PKG_VERSION").as_bytes())
            .ok_or("DBR-I001: invalid engine version")?;
        let mut packs = Vec::with_capacity(EMBEDDED.len());
        for &(id, bytes) in EMBEDDED {
            let pack = load_embedded(bytes, &engine)
                .map_err(|e| format!("DBR-I001: cannot load embedded pack {id}: {e}"))?;
            if pack.manifest().id != id {
                return Err(format!(
                    "DBR-I001: embedded pack identity does not match {id}"
                ));
            }
            packs.push(pack);
        }
        Ok(Self(packs))
    }
}

impl PackSource for Embedded {
    fn packs(&self) -> Result<&[Pack], String> {
        Ok(&self.0)
    }
}
