//! Root page handler.

use crate::handlers::structs::PortfolioTemplate;

/// Serves the single-page frontend via the Askama template.
///
/// The handler is infallible — the `Result` return type is dictated by
/// Askama's handler contract, and only template *rendering* (performed
/// by Axum's `IntoResponse` for `Template` types) can fail downstream.
///
/// `timestamp` reflects the moment of each request, not the deploy.
pub async fn home() -> Result<PortfolioTemplate, String> {
    let timestamp = chrono::Utc::now().timestamp();
    let template = PortfolioTemplate {
        title: "Portfolio OS".to_string(),
        timestamp,
    };
    Ok(template)
}