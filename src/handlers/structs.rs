use std::str::FromStr;

use serde::{Deserialize, Serialize};
use askama::Template;
use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

use crate::games::GameError;



#[derive(Serialize, Clone)]
pub struct LinkItem {
    pub label: &'static str,
    pub mask: &'static str,
    pub url: &'static str,
}

#[derive(Serialize)]
pub struct BasicRes {
    pub output: String,
}

#[derive(Deserialize)]
pub struct SenfEmailReq {
    pub from: String,
    pub subject: String,
    pub body: String,
}

#[derive(Template)]
#[template(path = "index.html")]
pub struct PortfolioTemplate {
    pub title: String,
    pub timestamp: i64,
}

pub struct Project {
    pub name: &'static str,
    pub desc: &'static str,
    pub stack: &'static str,
}

pub trait TerminalRenderable {
    fn header(&self) -> String;
    fn sections(&self) -> Vec<(String, String)>;
}

pub struct SectionContent<'a> {
    pub title: &'a str,
    pub content: &'a str,
}

#[derive(Deserialize)]
pub struct CreateRoomReq {
    pub game: String,
    pub name: Option<String>,
    pub fig: Option<char>,
    pub vs_cpu: Option<bool>,
    pub req_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct JoinRoomReq {
    pub name: Option<String>,
    pub fig: Option<char>,
}

#[derive(Serialize)]
pub struct JoinRoomResp {
    pub token: String,
    pub joined: String,
    pub room_id: String,
}

#[derive(Serialize)]
pub struct CreateRoomResp {
    pub room_id: String,
    pub token: String,
}

pub struct ClaimedSeat {
    pub token: String,
    pub joined: String,
    pub room_id: String,
}

pub struct ApiError(pub StatusCode, pub String);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SiteKind {
    HelpOs,
    HelpGames,
    About,
    Keys,
    Links,
    Resume,
    Github,
    RobotsTxt,
    SecurityTxt,
    Sitemap,
    LlmsTxt,
    Favicon,
}

impl TerminalRenderable for Project {
    fn header(&self) -> String {
        self.name.to_string()
    }

    fn sections(&self) -> Vec<(String, String)> {
        let mut blocks = Vec::new();

        if !self.desc.trim().is_empty() {
            blocks.push(("Descrição".to_string(), self.desc.to_string()));
        }
        if !self.stack.trim().is_empty() {
            blocks.push(("Stacks".to_string(), self.stack.to_string()));
        }

        blocks
    }
}

impl<'a> TerminalRenderable for SectionContent<'a> {
    fn header(&self) -> String {
        self.title.to_string()
    }

    fn sections(&self) -> Vec<(String, String)> {
        if self.title == "Projetos" {
            vec![("@RAW".to_string(), self.content.to_string())]
        } else {
            vec![("".to_string(), self.content.to_string().trim().to_string())]
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let code = self.0.as_u16();
        (
            self.0,
            Json(json!({ "code": code, "message": self.1 })),
        ).into_response()
    }
}

impl From<GameError> for ApiError {
    fn from(e: GameError) -> Self {
        let (code, err) = e.as_tuple();
        ApiError(
            StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            err.to_string(),
        )
    }
}

impl FromStr for SiteKind {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "help_os" => Ok(Self::HelpOs),
            "help_games" => Ok(Self::HelpGames),
            "about" => Ok(Self::About),
            "keys" => Ok(Self::Keys),
            "links" => Ok(Self::Links),
            "resume" => Ok(Self::Resume),
            "github" => Ok(Self::Github),
            "robots_txt" => Ok(Self::RobotsTxt),
            "security_txt" => Ok(Self::SecurityTxt),
            "sitemap" => Ok(Self::Sitemap),
            "llms_txt" => Ok(Self::LlmsTxt),
            "favicon" => Ok(Self::Favicon),
            _ => Err("recurso desconhecido"),
        }
    }
}

impl SiteKind {
    pub fn canonical_path(self) -> Option<&'static str> {
        match self {
            Self::RobotsTxt => Some("/robots.txt"),
            Self::SecurityTxt => Some("/.well-known/security.txt"),
            Self::Sitemap => Some("/sitemap.xml"),
            Self::LlmsTxt => Some("/llms.txt"),
            Self::Favicon => Some("/favicon.ico"),
            _ => None,
        }
    }
}
