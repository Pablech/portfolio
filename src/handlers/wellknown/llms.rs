use std::sync::LazyLock;

const LLMS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/llms.txt"));

pub static LLMS_OUT: LazyLock<String> = LazyLock::new(|| { LLMS.trim_end().to_string() });
