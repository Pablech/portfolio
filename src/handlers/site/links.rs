//! Masked external links served as raw JSON.
//!
//! The frontend fetches this list and displays only `label`/`mask`;
//! the real `url` is revealed on explicit user action (a click
//! targeting the dedicated endpoint), keeping raw destinations out of
//! the terminal transcript.

use std::sync::LazyLock;

use crate::handlers::structs::LinkItem;

/// The static link registry. Adding a link is a one-row change here.
const LINKS: &[LinkItem] = &[
    LinkItem { label: "Github", mask: "@Pablech", url: "https://www.github.com/Pablech" },
    LinkItem { label: "Linkedin", mask: "in/Pablo-Echagüe", url: "https://www.linkedin.com/in/pablo-echag%C3%BCe-140318395/" },
];

/// Serialized JSON of [`LINKS`], generated once.
///
/// Serialization of a static slice of `&'static str` fields cannot fail;
/// the `unwrap` documents that the payload is valid by construction.
pub static LINKS_JSON: LazyLock<String> = LazyLock::new(|| {
    serde_json::to_string(LINKS).unwrap()
});