//! Compile-time embedded discovery-file bodies.
//!
//! Each submodule owns exactly one response body consumed by
//! [`crate::handlers::registry::serve`]. Files are read from `/static`
//! via `include_str!`/`include_bytes!` at build time, then normalized
//! once (lazy `LazyLock` statics) so per-request cost is a pointer
//! dereference.
//!
//! Exposure note: these files are the site's public "front door" —
//! robots.txt, llms.txt and security.txt deliberately describe the API
//! surface for crawlers, AI agents and security researchers. Their
//! content is policy, not secrecy.

pub mod robots;
pub mod security;
pub mod sitemap;
pub mod llms;
pub mod favicon;