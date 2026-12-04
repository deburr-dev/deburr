//! The edge: builds the adapters and hands them to the commands. Stub until 0.1.0:
//! it answers `--version` and otherwise says what exists.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version" | "-V") => {
            println!("deburr {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(_) | None => {
            eprintln!(
                "deburr {}: the checker is not implemented yet; milestone M0 delivers the proved kernel (docs/spec/kernel.md)",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::from(2)
        }
    }
}
