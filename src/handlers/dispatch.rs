//! Thin route adapters between Axum routes and the content registry.
//!
//! Most well-known paths serve purely static, compile-time-embedded
//! bodies, so their handlers are one-liners delegating to
//! [`serve`]. The one dynamic member is
//! [`app_dispatch`], which additionally routes `/app/github` through the
//! live [`GitHub`] client and therefore opts out of caching entirely.

use std::{str::FromStr, sync::Arc};
use axum::{Json, extract::{Path, State}, http::{header, StatusCode}, response::{IntoResponse, Response}};

use crate::{handlers::{registry::serve, structs::{BasicRes, SiteKind}}};
use crate::repositories::github::client::GitHub;

/// Unified dispatcher for `/app/:kind`.
///
/// Resolves `kind` against [`SiteKind::from_str`]; unknown kinds yield a
/// `404` with the standard [`BasicRes`] JSON envelope (the frontend
/// prints `output` verbatim, so the message is user-facing).
///
/// Caching: every static kind inherits `no-store` from the global
/// security-header middleware. Only the *live* kind (`Github`) needs an
/// explicit header because its freshness depends on the remote fetch —
/// and it also stays `no-store`, so effectively nothing under `/app` is
/// cached by intermediaries.
pub async fn app_dispatch(State(gh): State<Arc<GitHub>>,
    Path(kind): Path<String>) -> Response {

    let Ok(kind) = SiteKind::from_str(&kind) else {
        let msg = format!("endpoint desconhecido: /app/{}", kind);
        return (
            StatusCode::NOT_FOUND,
            Json(BasicRes {
                output: msg,
            }),
        ).into_response();
    };

    match kind {
        SiteKind::Github => {
            let output = gh.get_github_json().await;
            (
                [(header::CACHE_CONTROL, "no-store")],
                Json(BasicRes { output }),
            ).into_response()
        }
        _ => serve(kind)
    }
}

/// Serves the embedded `robots.txt`.
pub async fn robots_txt() -> Response { serve(SiteKind::RobotsTxt) }

/// Serves the embedded RFC 9116 `security.txt`.
pub async fn security_txt() -> Response { serve(SiteKind::SecurityTxt) }

/// Serves the embedded `sitemap.xml`.
pub async fn sitemap() -> Response { serve(SiteKind::Sitemap) }

/// Serves the embedded `llms.txt` portfolio description for AI agents.
pub async fn llms_txt() -> Response { serve(SiteKind::LlmsTxt) }

/// Serves the embedded favicon.
pub async fn favicon() -> Response { serve(SiteKind::Favicon) }