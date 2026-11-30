//! DTOs of the GitHub integration, split by direction:
//!
//! - Inbound ([`Repo`], [`RepoContent`], [`RepoLinks`]): shapes of the
//!   GitHub REST responses we consume. Fields map to the API's JSON;
//!   unknown fields are silently ignored by Serde, so upstream API
//!   additions never break deserialization.
//! - Outbound ([`RepoInfo`], [`RepoFile`]): the site's own payload
//!   served at `/app/github`, with README contents embedded and
//!   non-README files stubbed (see [`crate::repositories::github::client::GitHub::get_github_json`]).

use serde::{Deserialize, Serialize};

/// A repository entry from `GET /user/repos` (subset we use).
#[derive(Debug, Deserialize)]
pub struct Repo {
    /// GitHub numeric repository id.
    pub id: u64,
    /// Short name (e.g. `pablech-dev`).
    pub name: String,
    /// Fully qualified name (`owner/repo`) used in subsequent calls.
    pub full_name: String,
    /// Absolute HTML URL, surfaced to visitors.
    pub html_url: String,
    /// Visibility flag — the public listing filters these out.
    pub private: bool,
    /// Repository description, optional upstream.
    pub description: Option<String>,
    /// Primary language, optional upstream.
    pub language: Option<String>,
}

/// One entry of a repository's root contents listing.
#[derive(Debug, Deserialize)]
pub struct RepoContent {
    /// File name (used to detect and skip the README).
    pub name: String,
    /// Full path within the repository.
    pub path: String,
    /// Entry type (`file`, `dir`, `symlink`...).
    pub r#type: String,
    /// Size in bytes.
    pub size: u32,
    /// Related URLs of the entry.
    #[serde(rename = "_links")]
    pub links: RepoLinks,
}

/// URL bundle attached to each content entry.
#[derive(Debug, Deserialize, Clone)]
pub struct RepoLinks {
    /// Raw git blob URL.
    pub git: String,
    /// API self URL (absent for some entry types).
    #[serde(rename = "self")]
    pub self_link: Option<String>,
    /// Human-facing HTML URL.
    pub html: String,
}

/// One file in the outbound payload. `code` is either real content
/// (README) or an explanatory stub (everything else).
#[derive(Serialize)]
pub struct RepoFile {
    /// File name as shown to the visitor.
    pub name: String,
    /// File content or placeholder text.
    pub code: String,
}

/// One repository in the outbound `/app/github` payload — the site's
/// curated projection of a GitHub repo, not the API's shape.
#[derive(Serialize)]
pub struct RepoInfo {
    /// GitHub numeric id (stable key for the frontend).
    pub id: u64,
    /// Short repository name.
    pub name: String,
    /// Description, defaulted when absent.
    pub desc: String,
    /// Primary language, defaulted when absent.
    pub lang: String,
    /// Absolute HTML URL.
    pub url: String,
    /// README + stubbed listing of other files.
    pub files: Vec<RepoFile>,
}