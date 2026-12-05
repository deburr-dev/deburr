//! The offline command surface. Only the binary supplies streams and filesystem adapters.

mod args;
mod plan;
mod render;
mod request;

pub use args::{CheckArgs, Command, PlanArgs, parse};
pub use plan::decode_plan;
pub use render::{check, check_plan, explain, pack_error, packs, safe_text};

pub fn incomplete_status() -> u8 {
    deburr_kernel::exit::exit_status(deburr_kernel::verdict::Sev::Error, &[], true)
}

pub const USAGE: &str = "Usage:
  deburr check [--layout live|home=DIR] [--tool-version TOOL=VERSION] [OPTIONS] [PATH ...]
  deburr check --layout gripsack[=ENV] --gripsack-plan FILE|- [OPTIONS] ROOT
  deburr check --request - [OPTIONS]
  deburr explain CODE
  deburr packs list
  deburr --version

OPTIONS: --format human|json|json=v1  --fail-on error|warning  --no-probe  --locked
Live and home layouts default to the current directory. Requests require explicit paths.
Gripsack reads an external plan from FILE (relative to this invocation) or standard input.
Use --tool-version TOOL=VERSION for a known target version; --request cannot be combined.
Recursive scans do not follow directory links. File links inside a scanned directory
must resolve beneath it; pass a linked directory explicitly to scan its contents.
Only embedded packs are used; this release never probes tools or applies fixes.";
