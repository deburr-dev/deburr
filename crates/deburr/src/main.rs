//! The edge: builds the adapters and hands them to the commands. Stub until M1.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "deburr {}: not implemented yet (milestone M0 builds the kernel)",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::from(2)
}
