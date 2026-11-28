use std::{sync::Arc,};
use axum::{
    Router, middleware::self, routing::{get, post}
};
use tower_governor::{
    governor::GovernorConfigBuilder, 
    GovernorLayer,
    key_extractor::SmartIpKeyExtractor
};
use axum::http::{HeaderValue, HeaderName};
use tower::ServiceBuilder;
use tower_http::{set_header::SetResponseHeaderLayer, services::ServeDir};

use crate::{games::{GameHub, ws_handler}, handlers::dispatch, repositories::github::client::GitHub, state::AppState};
use crate::handlers::site;
use crate::core::{
    env::EnvSetting,
    logging::{log_rate_limit, request_logger},
    tartip::tarpit_scanners,
    ddos::TarpitState,
    security_header::security_header,
};

pub fn create_router(gh: Arc<GitHub>, env: Arc<EnvSetting>, games: Arc<GameHub>) -> Router {
    let serve_assets = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("cache-control"),
            HeaderValue::from_static("public, max-age=3600"),
        ))
        .service(ServeDir::new("assets"));

    let state = AppState { gh, env, games };
    let tarpit = Arc::new(TarpitState::new());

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

    Router::new()
        .route("/", get(site::home::home))
        .merge(app_router)
        .merge(wellknown_router)
        .merge(games_router)
        .nest("/api", api_router)
        .layer(middleware::from_fn(security_header))
        .layer(middleware::from_fn(security_header))
        .layer(middleware::from_fn(request_logger))
        .layer(middleware::from_fn(log_rate_limit))
        .layer(middleware::from_fn_with_state(tarpit.clone(), tarpit_scanners))
        .nest_service("/assets", serve_assets)
        .with_state(state)
}