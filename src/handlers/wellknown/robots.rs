//! Embedded `robots.txt` body.
//!
//! Same embedding/lazy-normalization pattern as [`super::llms`]. Whether
//! agents are allowed or disallowed per path is policy declared in
//! `static/robots.txt` — kept out of code so it can be reviewed as a
//! single text artifact alongside llms.txt.

use std::sync::LazyLock;

/// Raw `robots.txt` source, embedded from `static/` at build time.
const ROBOTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/robots.txt"));

/// Normalized body served by the robots.txt handler: trailing
/// whitespace stripped once, lazily, on first access.
pub static ROBOTS_OUT: LazyLock<String> = LazyLock::new(|| { ROBOTS.trim_end().to_string() });