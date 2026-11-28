use axum::{http::{header, StatusCode}, response::{IntoResponse, Response}};
use std::borrow::Cow;

use super::structs::SiteKind;
use super::site::about::ABOUT_OUTPUT;
use super::site::keys::KEYS_OUTPUT;
use super::site::links::LINKS_JSON;
use super::site::help::{HELP_OS_OUT, HELP_GAMES_OUT};
use super::site::resume::RESUME_PDF_BYTES;
use super::wellknown::llms::LLMS_OUT;
use super::wellknown::robots::ROBOTS_OUT;
use super::wellknown::security::SECURITY_TXT;
use super::wellknown::sitemap::SITEMAP_XML;
use super::wellknown::favicon::FAVICON_ICO;

enum PreparedBody {
    Output { body: Cow<'static, str> },
    RawJson { body: &'static str },
    Text { content_type: &'static str, body: &'static str },
    Bytes { content_type: &'static str, disposition: Option<&'static str>, body: &'static [u8] },
}

impl IntoResponse for PreparedBody {
    fn into_response(self) -> Response {
        match self {
            Self::Output { body } => (
                [(header::CONTENT_TYPE, "application/json")],
                axum::Json(serde_json::json!({ "output": body })),
            ).into_response(),

            Self::RawJson { body } => (
                [(header::CONTENT_TYPE, "application/json")],
                body,
            ).into_response(),

            Self::Text { content_type, body } => (
                [(header::CONTENT_TYPE, content_type)],
                body,
            ).into_response(),

            Self::Bytes { content_type, disposition, body } => {
                let mut res = (
                    StatusCode::OK,
                    [(header::CONTENT_TYPE, content_type)],
                    body,
                ).into_response();
                if let Some(d) = disposition {
                    res.headers_mut().insert(header::CONTENT_DISPOSITION, d.parse().unwrap());
                }
                res
            }
        }
    }
}

pub fn serve(kind: SiteKind) -> Response {
    let body = match kind {
        SiteKind::HelpOs => PreparedBody::Output {
            body: Cow::Borrowed(HELP_OS_OUT.as_str()),
        },
        SiteKind::HelpGames => PreparedBody::Output {
            body: Cow::Borrowed(HELP_GAMES_OUT.as_str()),
        },
        SiteKind::About => PreparedBody::Output {
            body: Cow::Borrowed(ABOUT_OUTPUT.as_str()),
        },
        SiteKind::Keys => PreparedBody::Output {
            body: Cow::Borrowed(KEYS_OUTPUT.as_str()),
        },
        SiteKind::Links => PreparedBody::RawJson {
            body: LINKS_JSON.as_str(),
        },
        SiteKind::Resume => PreparedBody::Bytes {
            content_type: "application/pdf",
            disposition: Some("inline; filename=\"curriculo-pablo.pdf\""),
            body: RESUME_PDF_BYTES,
        },
        SiteKind::Favicon => PreparedBody::Bytes {
            content_type: "image/x-icon",
            disposition: None,
            body: FAVICON_ICO,
        },

        SiteKind::RobotsTxt => PreparedBody::Text {
            content_type: "text/plain; charset=utf-8", body: &ROBOTS_OUT,
        },
        SiteKind::SecurityTxt => PreparedBody::Text {
            content_type: "text/plain; charset=utf-8", body: &SECURITY_TXT,
        },
        SiteKind::LlmsTxt => PreparedBody::Text {
            content_type: "text/plain; charset=utf-8", body: &LLMS_OUT,
        },
        SiteKind::Sitemap => PreparedBody::Text {
            content_type: "application/xml; charset=utf-8", body: SITEMAP_XML.as_str(),
        },

        SiteKind::Github => unreachable!("github é servido pelo dispatch async"),
    };

    body.into_response()
}