//! Router construction and the global middleware stack.
//!
//! This is the single place where routing, rate limiting and middleware
//! ordering are defined. The stack, from outermost to innermost, is:
//!
//! 1. [`tarpit_scanners`] — probes for sensitive paths are stalled on 404.
//! 2. [`log_rate_limit`] — rate-limit events are logged.
//! 3. [`request_logger`] — structured per-request log line.
//! 4. [`security_header`] — security headers on every response.
//! 5. Per-route [`GovernorLayer`]s — tighter limits on email and games.
//!
//! Static assets are served *outside* the middleware stack so their
//! 24h `Cache-Control` is not overridden by the security-header layer.
//!
//! Rate limiter configurations are intentionally leaked with
//! [`std::boxed::Box::leak`]: they must live for the whole program
//! (`'static`) and cannot be cloned after `finish()`.

use std::{sync::Arc, convert::Infallible};
use axum::{
    Router, middleware, routing::{get, post}, body::Body, extract::Request, response::Response, middleware::Next,
};
use tower_governor::{
    governor::GovernorConfigBuilder,
    GovernorLayer,
    key_extractor::SmartIpKeyExtractor
};
use axum::http::{HeaderValue, HeaderName};
use tower::{ServiceBuilder, ServiceExt};
use tower_http::{set_header::SetResponseHeaderLayer, services::ServeDir};

use crate::{games::{GameHub, ws_handler}, handlers::dispatch, repositories::github::client::GitHub, state::AppState};
use crate::handlers::site;
use crate::core::{
    env::EnvSetting,
    logging::{log_rate_limit, request_logger},
    tarpit::tarpit_scanners,
    ddos::TarpitState,
    security_header::security_header,
};

/// Builds the complete application router.
///
/// Sub-routers are assembled independently and merged so each logical
/// surface (site, discovery files, games, email) carries its own rate
/// limit without affecting the others.
///
/// Parameters are shared, factory-owned handles: [`GitHub`] for live
/// content, [`EnvSetting`] for configuration and [`GameHub`] for the
/// game backend.
pub fn create_router(gh: Arc<GitHub>, env: Arc<EnvSetting>, games: Arc<GameHub>) -> Router {
    // Assets bypass the middleware stack (nest_service below) so the
    // long-lived cache header applied here survives untouched.
    let serve_assets = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("cache-control"),
            HeaderValue::from_static("public, max-age=3600"),
        ))
        .service(ServeDir::new("assets"));
    // Docs bypass the middleware stack (nest_service below): the
    // rustdoc output carries its own embedded CSS/assets, and the
    // 24h cache header applied here must not be overridden by the
    // no-store of the security-header layer.
    let serve_docs = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("cache-control"),
            HeaderValue::from_static("public, max-age=86400"),
        ))
        .service(ServeDir::new("docs"));
    
    // Routes requests for the docs subdomain directly to the docs
    // service, bypassing the main site router and security middleware.
    let docs_host_router = {
        let docs_svc = serve_docs.clone();
        middleware::from_fn(move |req: Request<Body>, next: Next| {
            let svc = docs_svc.clone();
            async move {
                let is_docs_host = req
                    .headers()
                    .get(axum::http::header::HOST)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|h| {
                        let host_only = h.split(':').next().unwrap_or(h);
                        host_only.eq_ignore_ascii_case("docs.pablech-dev.com")
                    });

                if is_docs_host {
                    let res: Result<Response, Infallible> = Ok(svc.oneshot(req).await.unwrap().map(Body::new));
                    res
                } else {
                    Ok(next.run(req).await)
                }
            }
        })
    };

    let state = AppState { gh, env, games };
    let tarpit = Arc::new(TarpitState::new());

    // Leaked on purpose: GovernorLayer requires &'static configs.
    let create_rate_limit = |per_sec: u64, burst: u32| {
        Box::leak(Box::new(
            GovernorConfigBuilder::default()
                .key_extractor(SmartIpKeyExtractor)
                .per_second(per_sec).burst_size(burst)
                .finish().unwrap()
            )
        )
    };

    let email_conf = create_rate_limit(1, 2);
    let game_conf = create_rate_limit(1, 3);
    let site_conf = create_rate_limit(1, 3);

    let api_router = Router::new()
        .route("/send-email", post(site::email::send_email).layer(GovernorLayer { config: email_conf }));

    let app_router = Router::new()
        .route("/app/:kind", get(dispatch::app_dispatch))
        .layer(GovernorLayer { config: site_conf });

    let wellknown_router = Router::new()
        .route("/.well-known/security.txt", get(dispatch::security_txt))
        .route("/robots.txt", get(dispatch::robots_txt))
        .route("/llms.txt", get(dispatch::llms_txt))
        .route("/favicon.ico", get(dispatch::favicon))
        .route("/sitemap.xml", get(dispatch::sitemap));

    let games_router = Router::new()
        .route("/games/rooms", post(site::game::create_room))
            .layer(GovernorLayer { config: game_conf })
        .route("/games/rooms/:room_id/join", post(site::game::join_room))
        .route("/games/ws/:room_id", get(ws_handler));

    let app_stack = Router::new()
        .route("/", get(site::home::home))
        .merge(app_router)
        .merge(wellknown_router)
        .merge(games_router)
        .nest("/api", api_router)
        .layer(middleware::from_fn(security_header))
        .layer(middleware::from_fn(request_logger))
        .layer(middleware::from_fn(log_rate_limit))
        .layer(middleware::from_fn_with_state(tarpit, tarpit_scanners))
        .nest_service("/assets", serve_assets)
        .nest_service("/docs", serve_docs)
        .with_state(state);

    app_stack.layer(docs_host_router)
}