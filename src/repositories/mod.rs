//! Outbound clients: integrations the site *calls*, as opposed to
//! routes it serves.
//!
//! - [`github`]: GitHub REST integration powering `/app/github` —
//!   repository listing with READMEs, under a process-wide TTL cache.
//! - [`http`]: the shared HTTP client wrapper (`HttpC`) providing
//!   timeouts and retry policy for every outbound call.
//!
//! Clients are stateful (cache, configuration) but cheap to clone via
//! `Arc` at the state layer; none of them hold per-request data.

pub mod github;
pub mod http;