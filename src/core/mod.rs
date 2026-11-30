//! Cross-cutting infrastructure: configuration, logging, middleware and
//! request-scoped extractors.
//!
//! Everything here is request-agnostic or request-*adjacent*: nothing in
//! this module knows about specific routes. Handlers should depend on
//! these pieces, never the other way around.

pub mod env;
pub mod logging;
pub mod tarpit;
pub mod ddos;
pub mod extract;
pub mod security_header;