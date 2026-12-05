//! Format-1 pack compiler and embedded loader. Compilation alone confers no trust.

mod canonical;
mod compiler;
mod input;
pub mod report;
mod schema;
mod types;

pub use compiler::{compile, load_embedded};
pub use types::*;
