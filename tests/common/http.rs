use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;
use axum::{body::Body, http::Request, response::Response};

use site::{app::create_router, core::env::EnvSetting, games::GameHub, repositories::{github::client::GitHub, http::client::HttpC}};

static FAKE_IP: AtomicUsize = AtomicUsize::new(1);

pub fn make_app() -> axum::Router {
    let env = std::sync::Arc::new(EnvSetting::new());
    let httpc = HttpC::new(&env);
    let gh = std::sync::Arc::new(GitHub::new(&env, &httpc));
    let games = std::sync::Arc::new(GameHub::new(30, 30, 5, 1));
    create_router(gh, env, games)
}

pub async fn get(app: axum::Router, path: &str) -> Response {
    let ip = FAKE_IP.fetch_add(1, Ordering::Relaxed);
    let xff = format!("203.0.113.{ip}");
    app.oneshot(
        Request::get(path)
            .header("x-forwarded-for", xff)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap()
}

pub async fn body_str(res: Response) -> String {
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn ct(res: &Response) -> String {
    res.headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

pub fn cc(res: &Response) -> String {
    res.headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}