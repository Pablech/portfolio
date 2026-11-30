//! Shared DTOs, the [`SiteKind`] taxonomy and the [`ApiError`] envelope.
//!
//! This module is the vocabulary of the HTTP API: request bodies the
//! frontend sends, response shapes it parses, and the error type every
//! fallible handler converts into. DTO pairs that travel together
//! (e.g. [`CreateRoomReq`]/[`CreateRoomResp`]) are documented as pairs —
//! the field meanings are stated once at the pair level to avoid
//! repeating identical contracts on symmetric types.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use askama::Template;
use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

use crate::games::GameError;

/// A masked external link, pairing a human-readable label with the
/// display text (`mask`) shown to visitors and the real target (`url`).
///
/// Masking is deliberate: the site exposes a `/app/links`-derived
/// listing where the underlying URL is not rendered in the terminal,
/// only fetched through the dedicated links handler.
#[derive(Serialize, Clone)]
pub struct LinkItem {
    /// Short identifier shown as the entry title.
    pub label: &'static str,
    /// Display text replacing the raw URL in terminal output.
    pub mask: &'static str,
    /// Real destination, served only by the dedicated links endpoint.
    pub url: &'static str,
}

/// The standard single-field response envelope.
///
/// The simulated web terminal prints `output` verbatim, so handlers put
/// fully formatted (terminal-renderable) text here.
#[derive(Serialize)]
pub struct BasicRes {
    /// Pre-formatted content, printed as-is by the frontend.
    pub output: String,
}

/// Request body of `POST /api/send-email`.
///
/// All three fields are filled interactively by the terminal UI
/// (sequential prompts), not parsed from command flags.
#[derive(Deserialize)]
pub struct SenfEmailReq {
    /// Sender-provided reply-to address (free-form, not validated here).
    pub from: String,
    /// Email subject line.
    pub subject: String,
    /// Email body, plain text.
    pub body: String,
}

/// Askama template context for the single-page frontend.
///
/// `timestamp` is exposed to the template for cache-busting or
/// client-side display purposes; `title` feeds `<title>`.
#[derive(Template)]
#[template(path = "index.html")]
pub struct PortfolioTemplate {
    /// Page title.
    pub title: String,
    /// Unix timestamp of the render/deploy moment.
    pub timestamp: i64,
}

/// A static portfolio project entry rendered in terminal output.
///
/// Blank `desc`/`stack` fields are skipped by the formatter rather than
/// printed as empty blocks.
pub struct Project {
    /// Project name (rendered as the block header).
    pub name: &'static str,
    /// One-paragraph description, optional when blank.
    pub desc: &'static str,
    /// Comma/space-separated technology list, optional when blank.
    pub stack: &'static str,
}

/// Trait for content that can be flattened into the terminal layout.
///
/// Implementations decide which blocks exist; [`crate::handlers::formatters::format_section`]
/// decides how they look. The two-string tuples are `(title, content)`
/// where the reserved title `"@RAW"` means "indent minimally, preserve
/// my spacing".
pub trait TerminalRenderable {
    /// Block header line (usually a name or section title).
    fn header(&self) -> String;
    /// Ordered list of `(title, content)` sub-blocks.
    fn sections(&self) -> Vec<(String, String)>;
}

/// A generic titled content block handed to the formatter.
pub struct SectionContent<'a> {
    /// Block title; `"Projetos"` and `"@RAW"` trigger special formatting.
    pub title: &'a str,
    /// Pre-rendered content lines.
    pub content: &'a str,
}

/// Request body of `POST /games/rooms`.
///
/// All fields but `game` are optional: the backend fills sensible
/// defaults (random seat naming, default figure) when they are absent.
/// See [`CreateRoomResp`] for the symmetric response.
#[derive(Deserialize)]
pub struct CreateRoomReq {
    /// Game identifier (e.g. `"connect4"`, `"battleship"`).
    pub game: String,
    /// Desired player name; auto-assigned when `None`.
    pub name: Option<String>,
    /// Desired board figure (single char); default per game when `None`.
    pub fig: Option<char>,
    /// `true` to seat a CPU opponent instead of waiting for a human.
    pub vs_cpu: Option<bool>,
    /// Client-generated idempotency key: retries of the same request
    /// with the same `req_id` must not create duplicate rooms.
    pub req_id: Option<String>,
}

/// Request body of `POST /games/rooms/:room_id/join`.
///
/// Symmetric to [`CreateRoomReq`] minus room-scoped fields (game, mode,
/// idempotency): a joiner only declares identity.
#[derive(Debug, Deserialize)]
pub struct JoinRoomReq {
    /// Desired player name; auto-assigned when `None`.
    pub name: Option<String>,
    /// Desired board figure; must not collide with figures already taken.
    pub fig: Option<char>,
}

/// Response for a successful join.
#[derive(Serialize)]
pub struct JoinRoomResp {
    /// Seat token authenticating WS commands for this player.
    pub token: String,
    /// Display name actually assigned (may differ from the request).
    pub joined: String,
    /// Room joined, echoed for client-side session persistence.
    pub room_id: String,
}

/// Response for a successful room creation.
///
/// Same fields as [`JoinRoomResp`] minus `joined` — the creator's
/// identity comes from the request, not from server-side assignment.
#[derive(Serialize)]
pub struct CreateRoomResp {
    /// Created room identifier.
    pub room_id: String,
    /// Seat token for the creating player.
    pub token: String,
}

/// Domain-level result of a seat claim, converted into
/// [`CreateRoomResp`]/[`JoinRoomResp`] by the handlers.
pub struct ClaimedSeat {
    /// Seat token.
    pub token: String,
    /// Assigned display name.
    pub joined: String,
    /// Room identifier.
    pub room_id: String,
}

/// The single HTTP error envelope of the API.
///
/// Serializes as `{"code": <u16>, "message": <str>}`. Constructed from
/// domain errors via [`From<GameError>`]; handlers return
/// `Result<_, ApiError>` and never hand-format errors.
pub struct ApiError(pub StatusCode, pub String);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
/// Taxonomy of everything reachable through `/app/:kind` and the
/// well-known routes.
///
/// Doubles as the dispatch key for [`crate::handlers::registry::serve`]
/// and as the canonical-path source for sitemap generation
/// ([`SiteKind::canonical_path`]).
pub enum SiteKind {
    /// Terminal help for site commands.
    HelpOs,
    /// Terminal help for game commands.
    HelpGames,
    /// About text.
    About,
    /// Public keys listing.
    Keys,
    /// Masked external links (raw JSON).
    Links,
    /// Résumé PDF.
    Resume,
    /// Live GitHub data — served only by the async dispatcher.
    Github,
    /// `robots.txt`.
    RobotsTxt,
    /// RFC 9116 `security.txt`.
    SecurityTxt,
    /// `sitemap.xml`.
    Sitemap,
    /// `llms.txt`.
    LlmsTxt,
    /// Favicon.
    Favicon,
}

impl TerminalRenderable for Project {
    /// Renders the project name as the header line.
    fn header(&self) -> String {
        self.name.to_string()
    }

    /// Emits `Descrição`/`Stacks` blocks, skipping blank fields.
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
    /// Renders the block title as the header line.
    fn header(&self) -> String {
        self.title.to_string()
    }

    /// Routes `Projetos` through the `@RAW` formatting path; everything
    /// else renders as a plain trimmed block.
    fn sections(&self) -> Vec<(String, String)> {
        if self.title == "Projetos" {
            vec![("@RAW".to_string(), self.content.to_string())]
        } else {
            vec![(String::new(), self.content.to_string().trim().to_string())]
        }
    }
}

impl IntoResponse for ApiError {
    /// Serializes the error into `{"code", "message"}` with the paired
    /// status code.
    fn into_response(self) -> Response {
        let code = self.0.as_u16();
        (
            self.0,
            Json(json!({ "code": code, "message": self.1 })),
        ).into_response()
    }
}

impl From<GameError> for ApiError {
    /// Maps a domain error to its HTTP equivalent using the backend's
    /// own status/message tuple; unknown codes degrade to `500`.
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

    /// Parses a URL path segment into a [`SiteKind`].
    ///
    /// Segment strings are snake_case and mirror the variant names.
    /// The error payload is a static message because the dispatcher
    /// rewrites it into a user-facing 404.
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
    /// Returns the canonical filesystem-style path for well-known kinds,
    /// or `None` for `/app`-only kinds.
    ///
    /// Used to generate sitemap entries from the enum instead of keeping
    /// a separate hardcoded list that could drift from the dispatch.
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