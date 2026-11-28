use std::sync::LazyLock;

const ROBOTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/robots.txt"));

pub static ROBOTS_OUT: LazyLock<String> = LazyLock::new(|| { ROBOTS.trim_end().to_string() });
