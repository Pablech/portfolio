use std::sync::LazyLock;

use crate::handlers::{
    structs::SectionContent,
    formatters::format_section,
};

const KEYS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/keys.txt"));

 pub static KEYS_OUTPUT: LazyLock<String> = LazyLock::new(|| {
    format_section(&[
        SectionContent {
            title: "Atalhos disponíveis", content: KEYS
        }
    ])
});
