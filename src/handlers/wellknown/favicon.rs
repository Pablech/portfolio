//! Embedded favicon binary.
//!
//! Unlike the text discovery files, this one is `include_bytes!` directly
//! — there is nothing to normalize, so no `LazyLock` wrapper is needed
//! and [`serve`](crate::handlers::registry::serve) hands the raw bytes
//! straight to the response.

/// Favicon bytes, embedded from `assets/favicon.ico` at build time.
pub const FAVICON_ICO: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/favicon.ico"));