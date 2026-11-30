//! User-Agent extraction with size bounding.

use axum::extract::Request;

/// Extracts the `User-Agent` header, truncated to 120 characters.
///
/// The cap bounds log-line size against maliciously enormous UA strings;
/// 120 characters covers every real browser/CLI signature. Falls back to
/// `"unknown"` when the header is absent or not valid UTF-8.
pub fn get_ua(req: &Request<axum::body::Body>) -> String {
    req.headers().get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown").chars()
        .take(120).collect()
}