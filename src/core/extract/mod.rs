//! Request-scoped extractors for client metadata.
//!
//! Small pure functions over the raw [`axum::http::Request`] headers. Both IP and
//! user-agent are trusted only as far as the reverse proxy is trusted:
//! see each module's docs for the header precedence chosen and why.

pub mod ip;
pub mod user_agent;