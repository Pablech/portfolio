//! Binary entry point.
//!
//! Boots logging, loads [`site::core::env::EnvSetting`], verifies the
//! outbound HTTP client is ready, then serves the router built by
//! [`site::app::create_router`] with per-connection socket info
//! (required by the IP-based rate limiters and tarpit).

use tracing::warn;
use tokio::net::TcpListener;
use std::sync::Arc;
use std::net::SocketAddr;

use site::{
    app::create_router, core::{
        env::EnvSetting, logging::configure_log,
    }, games::GameHub, repositories::{
        github::client::GitHub,
        http::client::HttpC,
    },
};

/// Program entry point.
///
/// Startup order matters: the log guard must outlive the whole run, and
/// `HttpC::ready()` gates the service — if the shared HTTP client is
/// unhealthy, we refuse to start instead of serving a degraded site.
///
/// # Errors
///
/// Returns an error if logging setup fails, `HttpC` reports itself not
/// ready, the configured address cannot be bound, or the server stops
/// unexpectedly.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _log_guard = configure_log();

    let env = EnvSetting::new();
    let httpc = HttpC::new(&env);
    let addr = format!("{}:{}", env.host, env.port);

    if !httpc.ready() {
        warn!("HttpC is not ready");
        return Err("HttpC not ready".into());
    }

    let gh = GitHub::new(&env, &httpc);
    let games = GameHub::new(
        env.reap_grace,
        env.orphan_ttl,
        env.seat_grace,
        env.rematch_timeout,
    );

    let shared_gh = Arc::new(gh);
    let shared_env = Arc::new(env);
    let shared_games = Arc::new(games);

    let app = create_router(shared_gh, shared_env, shared_games);
    tracing::info!("Listening on: {}", addr);
    let listener = TcpListener::bind(addr).await?;

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}