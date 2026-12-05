//! The offline command surface. Only the binary supplies streams and filesystem adapters.

mod args;
mod render;
mod request;

pub use args::{CheckArgs, Command, parse};
pub use render::{check, explain, pack_error, packs, safe_text};

pub fn incomplete_status() -> u8 {
    deburr_kernel::exit::exit_status(deburr_kernel::verdict::Sev::Error, &[], true)
}

pub const USAGE: &str = "Usage:
  deburr check [--layout live|home=DIR] [--tool-version TOOL=VERSION] [OPTIONS] [PATH ...]
  deburr check --request - [OPTIONS]
  deburr explain CODE
  deburr packs list
  deburr --version

OPTIONS: --format human|json|json=v1  --fail-on error|warning  --no-probe  --locked
Paths default to the current directory. The request form requires explicit paths.
Recursive scans do not follow directory links. File links inside a scanned directory
must resolve beneath it; pass a linked directory explicitly to scan its contents.
Only embedded packs are used; this release never probes tools or applies fixes.";
