//! Terminal-shortcuts listing.

use std::sync::LazyLock;

use crate::handlers::{
    structs::SectionContent,
    formatters::format_section,
};

/// Shortcut cheatsheet embedded from `static/keys.txt`.
const KEYS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/keys.txt"));

/// Rendered `keys` output: the cheatsheet wrapped in the standard
/// section layout, generated once.
pub static KEYS_OUTPUT: LazyLock<String> = LazyLock::new(|| {
    format_section(&[
        SectionContent {
            title: "Atalhos disponíveis", content: KEYS
        }
    ])
});