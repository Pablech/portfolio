use std::{str::FromStr, sync::Arc};
use axum::{Json, extract::{Path, State}, http::{header, StatusCode}, response::{IntoResponse, Response}};

use crate::{handlers::{registry::serve, structs::{BasicRes, SiteKind}}};
use crate::repositories::github::client::GitHub;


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

pub async fn robots_txt() -> Response { serve(SiteKind::RobotsTxt) }
pub async fn security_txt() -> Response { serve(SiteKind::SecurityTxt) }
pub async fn sitemap() -> Response { serve(SiteKind::Sitemap) }
pub async fn llms_txt() -> Response { serve(SiteKind::LlmsTxt) }
pub async fn favicon() -> Response { serve(SiteKind::Favicon) }