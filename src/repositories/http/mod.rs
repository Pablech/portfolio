//! Shared HTTP plumbing for outbound integrations.
//!
//! Wraps a single pooled `reqwest::Client` behind [`crate::repositories::http::client::HttpC`], adding
//! what raw reqwest doesn't give out of the box for this project's
//! needs: bounded retries with linear backoff, asymmetric retry policy
//! (4xx never retried, transport/5xx/parse retried), a readiness gate
//! for startup and JSON-only responses. All modules making outbound
//! calls (currently only `github`) depend on this — never on raw
//! `reqwest` — so connection pooling, timeouts and retry budget stay
//! configured in exactly one place.

pub mod client;