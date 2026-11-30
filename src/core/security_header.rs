//! Response-security middleware applied globally to the router.
//!
//! Runs *after* the handler (it decorates the outgoing response), which
//! is why it can set unconditional header values. Two intentional
//! consequences:
//!
//! - `Cache-Control: no-store` here wins over any handler-set cache
//!   header, so dynamic responses are never cached — except for assets,
//!   which are served outside this middleware by design (see
//!   [`crate::app::create_router`]).
//! - `insert` (not `append`) is used everywhere, so duplicates from
//!   upstream layers collapse to a single value.

use axum::{
    extract::Request,
    http::HeaderValue,
    middleware::Next,
    response::Response,
    http::header,
};

/// Applies the full security-header set to the outgoing response.
///
/// Headers set: `Cache-Control: no-store`, `X-Frame-Options: DENY`,
/// `X-Content-Type-Options: nosniff`, a strict `Referrer-Policy`, HSTS
/// with `includeSubDomains` (preload deliberately omitted), a minimal
/// `Permissions-Policy`, and a CSP that allows self-hosted scripts and
/// WebSocket connections to the production domain only. The CSP's
/// `wss://pablech-dev.com` entry is environment-specific — deploy to a
/// different domain and this string must be updated alongside it.
pub async fn security_header(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();

    h.insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    h.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    h.insert("X-Content-Type-Options", HeaderValue::from_static("nosniff"));
    h.insert("Referrer-Policy", HeaderValue::from_static("strict-origin-when-cross-origin"));
    h.insert("Strict-Transport-Security", HeaderValue::from_static("max-age=31536000; includeSubDomains"));
    h.insert("Permissions-Policy", HeaderValue::from_static("camera=(), microphone=(), geolocation=()"));
    h.insert("Content-Security-Policy", HeaderValue::from_static(
        "default-src 'self'; \
         script-src 'self'; \
         style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; \
         connect-src 'self' wss://pablech-dev.com; \
         frame-ancestors 'none'"
    ));

    res
}