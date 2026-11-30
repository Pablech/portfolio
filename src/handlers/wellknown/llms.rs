//! Embedded `llms.txt` body.
//!
//! Describes the portfolio for AI agents (sections, GitHub, projects).
//! Changing the portfolio content means editing `static/llms.txt` and
//! rebuilding — the embedded copy is frozen at compile time, which is
//! acceptable because the file changes at deploy cadence, not per
//! request.

use std::sync::LazyLock;

/// Raw `llms.txt` source, embedded from `static/` at build time.
const LLMS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/llms.txt"));

/// Normalized body served by the llms.txt handler: trailing whitespace
/// stripped once, lazily, on first access.
pub static LLMS_OUT: LazyLock<String> = LazyLock::new(|| { LLMS.trim_end().to_string() });