//! Client-IP extraction behind Cloudflare.
//!
//! Precedence: `cf-connecting-ip` first, then the leftmost entry of
//! `X-Forwarded-For`, then `"unknown"`. `cf-connecting-ip` wins because
//! it is set (and overwritten) by Cloudflare itself, while a client can
//! freely forge arbitrary `X-Forwarded-For` chains — trusting XFF ahead
//! of CF's header would let attackers rotate fake identities past the
//! tarpit and rate limits. Direct local traffic that bypasses the proxy
//! yields `"unknown"`.

use axum::http::Request;

/// Extracts the best-effort client IP from request headers.
///
/// Never fails: falls back to the literal string `"unknown"`, which
/// callers (tarpit, rate-limit logger) treat as unidentifiable and skip
/// bookkeeping for.
pub fn get_ip(req: &Request<axum::body::Body>) -> String {
    req.headers()
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            req.headers()
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.split(',').next().unwrap_or(s).trim())
        })
        .unwrap_or("unknown")
        .to_string()
}