//! Logging setup and request-log middleware.
//!
//! Two tracing layers run simultaneously: a compact console layer for
//! interactive use and a plain-text file layer with daily rotation under
//! `logs/`. Timestamps are rendered in UTC-3 (local operator preference).
//!
//! NOTE: the [`Targets`] filter keys on the literal target `"site"`,
//! which must match the crate (package) name — renaming the package
//! silently disables file/console logging for app-level events.

use axum::{
    extract::Request,
    middleware::Next,
    response::Response,
    http::StatusCode
};
use tracing::{warn, info, Level};
use time::{
    macros::format_description,
    UtcOffset,
};
use tracing_subscriber::{
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
    filter::Targets,
    fmt::time::OffsetTime,
};

use crate::core::extract::{
    user_agent::get_ua,
    ip::get_ip,
};

/// Middleware that logs rate-limit hits after the response is produced.
///
/// Runs downstream first so it can inspect the final status: only
/// `429 Too Many Requests` responses emit a `WARN` line, keyed by IP,
/// path and truncated user-agent (privacy: standard browser traffic is
/// never logged with IP at this layer).
pub async fn log_rate_limit(req: Request, next: Next) -> Response {
    let ip = get_ip(&req);
    let path = req.uri().path().to_string();
    let ua = get_ua(&req);

    let response = next.run(req).await;

    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        warn!("rate limit: IP {} on {} - user-agent: {}", ip, path, ua);
    }
    response
}

/// Middleware emitting one structured `INFO` line per completed request.
///
/// Deliberately excludes IP from the structured record (privacy policy:
/// browser traffic is not tracked per-IP); the user-agent is capped at
/// 120 chars by [`get_ua`] to bound log line size.
pub async fn request_logger(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let uri = req.uri().clone();
    let ua = get_ua(&req);

    let start = std::time::Instant::now();
    let response = next.run(req).await;
    let latency = start.elapsed();
    let status = response.status();

    info!(
        method = %method,
        status = %status,
        latency_ms = latency.as_millis() as u64,
        uri = %uri.path(),
        ua = &ua,
        "http"
    );

    response
}

/// Initialises the global subscriber and returns its guard.
///
/// The caller **must** bind the returned
/// [`tracing_appender::non_blocking::WorkerGuard`] for the whole program
/// lifetime; dropping it early truncates buffered file writes.
///
/// # Panics
///
/// Panics if the UTC-3 offset cannot be constructed or if a global
/// subscriber was already set (double initialization).
pub fn configure_log() -> tracing_appender::non_blocking::WorkerGuard {
    let timer = OffsetTime::new(
        UtcOffset::from_hms(-3, 0, 0).unwrap(),
        format_description!("[year]-[month]-[day] [hour]:[minute]:[second]"),
    );

    let filter = Targets::new()
        .with_target("site", Level::INFO)
        .with_target("tower_http", Level::INFO)
        .with_target("reqwest", Level::INFO);

    let file_appender = tracing_appender::rolling::daily("logs", "portfolio.logs");
    let (filter_writer, guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(filter).with(
            fmt::layer().with_timer(timer.clone()).with_target(false)
            .with_file(false).with_line_number(false).compact())
        .with(fmt::layer().with_timer(timer).with_target(false).with_ansi(false).with_writer(filter_writer)).init();
    guard
}