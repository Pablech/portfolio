//! HTTP handlers of the site, organized by responsibility.
//!
//! - [`dispatch`]: route adapters resolving a [`crate::handlers::structs::SiteKind`] to a response.
//! - [`registry`]: the static-content registry (`serve`) mapping kinds to
//!   compile-time-embedded bodies.
//! - [`structs`]: request/response DTOs, [`crate::handlers::structs::SiteKind`] and the
//!   [`crate::handlers::structs::ApiError`] envelope.
//! - [`formatters`]: terminal-style rendering of structured content.
//! - [`site`]: concrete handlers (home, email, games, static `pub const`s).
//! - [`wellknown`]: bodies of RFC 9116 `security.txt`, robots, sitemap,
//!   llms.txt and the favicon.
//!
//! Error philosophy: handlers never format their own errors — anything
//! fallible converts via [`crate::handlers::structs::ApiError`], whose body shape
//! (`{"code": .., "message": ..}`) is the single contract the frontend
//! relies on.

pub mod structs;
pub mod wellknown;
pub mod formatters;
pub mod site;
pub mod registry;
pub mod dispatch;