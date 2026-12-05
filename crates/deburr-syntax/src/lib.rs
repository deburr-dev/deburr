//! One parser per format producing the common spanned [`Tree`]; syntax errors as data.
//!
//! Spec: `docs/design/02-architecture.md` §4.2 and §4.3. Only TOML exists so far
//! ([`Format::Toml`]). `parse` is total: it never panics and always returns a tree (possibly
//! partial) plus the syntax errors found, so an editor can show diagnostics on a file that is
//! mid-edit.
//!
//! Spans are [`deburr_kernel::span::Span`] byte ranges into the parsed text. The span laws
//! (`tests/span_laws.rs`) are syntax-tier tests over those kernel types; this crate adds no
//! kernel decision.

mod toml_tree;
mod tree;

pub use tree::{
    Entry, FloatBits, Format, KeyText, Kind, Node, NodeId, SYNTAX_CODE, Seg, SyntaxError,
    TableOrigin, Tree,
};

/// Parse `text` as `format`. Total: always a tree, plus the syntax errors (code
/// [`SYNTAX_CODE`]). Text longer than `u32::MAX` bytes yields an empty tree and one error.
#[must_use]
pub fn parse(format: Format, text: &str) -> (Tree, Vec<SyntaxError>) {
    match format {
        Format::Toml => toml_tree::parse(text),
    }
}
