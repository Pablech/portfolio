//! GitHub REST client powering the `/app/github` live content.
//!
//! Caching contract ([`GitHub::get_github_json`]): the assembled JSON is
//! memoized for [`CACHE_TTL_SECS`] (2h). A cache **miss** is expensive —
//! it performs `1 + 2N` upstream calls (repo list, then README and
//! contents per repo) *inside the requesting HTTP call*, so the first
//! visitor after TTL expiry pays the full rebuild latency. Concurrent
//! misses on an expired entry may each rebuild independently (the
//! `RwLock` guards the memo, not the rebuild); acceptable at portfolio
//! traffic — switch to a `OnceCell`-style single-flight if it ever
//! isn't.
//!
//! Failure policy: fail-open. Upstream errors log a warning and
//! degrade to empty arrays / placeholder file stubs, so the site never
//! breaks because GitHub is down; freshness is sacrificed, never
//! availability.
//!
//! API-budget note: non-README files are intentionally listed but not
//! downloaded (a stub text explains it to the visitor) — the Contents
//! API is only touched at repository root, keeping the hourly quota
//! untouched by deep crawls.

use axum::http::HeaderValue;
use reqwest::{Method, header::{HeaderMap, AUTHORIZATION, USER_AGENT, ACCEPT}};
use serde_json::from_value;
use base64::{Engine as _, engine::general_purpose};
use tracing::warn;
use std::{sync::RwLock, time::Instant};

use crate::repositories::http::client::HttpC;
use crate::core::env::EnvSetting;
use crate::repositories::github::structs::{
    Repo, RepoContent, RepoFile, RepoInfo
};

/// Assembled-JSON lifetime before the next rebuild.
const CACHE_TTL_SECS: u64 = 7200;

/// Authenticated GitHub REST client with a memoized listing payload.
pub struct GitHub {
    /// Configuration source (token, user-agent, API base URL).
    env: EnvSetting,
    /// Shared HTTP client with timeout/retry policy.
    httpc: HttpC,
    /// Vendor media type enabling the base64 README payload.
    accept: String,
    /// Pre-assembled `Authorization` header value.
    auth_value: String,
    /// Outbound User-Agent, required by GitHub API etiquette.
    user_agent: String,
    /// Memoized `(payload, fetched-at)`, guarded for concurrent reads.
    cache: RwLock<Option<(String, Instant)>>,
}

impl GitHub {
    /// Builds a client from shared configuration and HTTP plumbing.
    ///
    /// Header values are validated here at construction time (the
    /// `parse().unwrap()` on the static media type and the `Bearer`
    /// assembly from env), so malformed env secrets surface at startup
    /// of the client rather than per request.
    pub fn new(env: &EnvSetting, httpc: &HttpC) -> Self {
        Self {
            env: env.clone(),
            httpc: httpc.clone(),
            accept: "application/vnd.github+json".parse().unwrap(),
            auth_value: format!("Bearer {}", env.git_token),
            user_agent: env.user_agent.clone(),
            cache: RwLock::new(None),
        }
    }

    /// Lists repositories visible to the token.
    ///
    /// When `include_private` is `false` (the site's usage), private
    /// repositories are filtered out client-side — the token must see
    /// them to know they exist, but the payload never includes them.
    ///
    /// # Errors
    ///
    /// Header construction, transport failures (via [`HttpC`]) and
    /// JSON deserialization all propagate boxed.
    pub async fn fetch_repos(&self, include_private: bool)
            -> Result<Vec<Repo>, Box<dyn std::error::Error + Send + Sync + 'static>> {

        let url: String = format!("{}/user/repos", self.env.url);

        let mut header = HeaderMap::new();
        header.insert(AUTHORIZATION, HeaderValue::from_str(&self.auth_value)?);
        header.insert(USER_AGENT, HeaderValue::from_str(&self.user_agent)?);

        let response = &self.httpc.request(
            Method::GET,
            &url,
            Some(header),
            None,
            None,
        ).await?;

        let repos: Vec<Repo> = from_value(response.clone())?;

        let filtered_repos: Vec<Repo> = if include_private {
            repos.into_iter().collect()
        } else {
            repos.into_iter().filter(|r| !r.private).collect()
        };

        Ok(filtered_repos)
    }

    /// Fetches and decodes a repository's README.
    ///
    /// Uses the GitHub vendor `Accept` type, which makes the Contents
    /// API return `content` as base64 — decoded here (newlines stripped
    /// as the API wraps them) into plain text.
    ///
    /// # Errors
    ///
    /// Transport, base64 and UTF-8 failures propagate boxed. A *missing*
    /// README is not an error — the caller receives the sentinel
    /// `"NO content"` and renders its own placeholder.
    pub async fn fetch_readme(&self, full_name: &str)
            -> Result<String, Box<dyn std::error::Error + Send + Sync>> {

        let url = format!("{}/repos/{}/readme", self.env.url, full_name);

        let mut header = HeaderMap::new();
        header.insert(USER_AGENT, HeaderValue::from_str(&self.user_agent)?);
        header.insert(ACCEPT, HeaderValue::from_str(&self.accept)?);
        header.insert(AUTHORIZATION, HeaderValue::from_str(&self.auth_value)?);

        let response = &self.httpc.request(
            Method::GET,
            &url,
            Some(header),
            None,
            None,
        ).await?;

        if let Some(content_b64) = response["content"].as_str() {
            let clean_b64 = content_b64.replace('\n', "");
            let bytes = general_purpose::STANDARD.decode(clean_b64)?;
            let readme_text = String::from_utf8(bytes)?;
            return Ok(readme_text);
        }

        Ok("NO content".to_string())
    }

    /// Lists a repository's root directory entries.
    ///
    /// # Errors
    ///
    /// Transport and deserialization failures propagate boxed.
    pub async fn fetch_structure(&self, full_name: &str)
            -> Result<Vec<RepoContent>, Box<dyn std::error::Error + Send + Sync + 'static>> {

        let url = format!("{}/repos/{}/contents/", self.env.url, full_name);

        let mut header = HeaderMap::new();
        header.insert(USER_AGENT, HeaderValue::from_str(&self.user_agent)?);
        header.insert(ACCEPT, HeaderValue::from_str(&self.accept)?);
        header.insert(AUTHORIZATION, HeaderValue::from_str(&self.auth_value)?);

        let response = &self.httpc.request(
            Method::GET,
            &url,
            Some(header),
            None,
            None,
        ).await?;

        let contents: Vec<RepoContent> = from_value(response.clone())?;
        Ok(contents)
    }

    /// The site's curated GitHub payload, memoized per [`CACHE_TTL_SECS`].
    ///
    /// Assembly: every public repo becomes a [`RepoInfo`] with its real
    /// README embedded; other root files are listed as stubs pointing
    /// visitors to the repository itself. Cache reads take the lock
    /// briefly; the rebuild runs unlocked and re-installs the memo at
    /// the end (see module docs for the concurrent-miss caveat).
    ///
    /// Infallible by design: upstream failures degrade to `"[]"` or
    /// placeholder content with a logged warning — the endpoint always
    /// answers.
    pub async fn get_github_json(&self) -> String {

        {
            let cache = self.cache.read().unwrap();
            if let Some((json, ts)) = cache.as_ref() {
                if ts.elapsed().as_secs() < CACHE_TTL_SECS {
                    return json.clone();
                }
            }
        }

        let repos = match self.fetch_repos(false).await {
            Ok(r) => r,
            Err(e) => {
                warn!("Erro ao buscar repos: {}", e);
                return "[]".to_string();
            }
        };

        let mut frontend_repos = Vec::new();

        for repo in repos {
            let desc = repo.description.clone().unwrap_or_else(|| "Sem descrição disponível.".to_string());
            let lang = repo.language.clone().unwrap_or_else(|| "N/A".to_string());

            let mut files = Vec::new();

            if let Ok(readme_text) = self.fetch_readme(&repo.full_name).await {
                files.push(RepoFile {
                    name: "README.md".to_string(),
                    code: readme_text,
                });
            } else {
                files.push(RepoFile {
                    name: "README.md".to_string(),
                    code: "// Sem README encontrado.".to_string(),
                });
            }

            if let Ok(structure) = self.fetch_structure(&repo.full_name).await {
                for item in structure {
                    if item.name.to_lowercase() != "readme.md" {
                        files.push(RepoFile {
                            name: item.name,
                            code: "// O código deste ficheiro não foi descarregado para poupar a API.\n// Abre o repositório original para veres o código!".to_string(),
                        });
                    }
                }
            }

            frontend_repos.push(RepoInfo {
                id: repo.id,
                name: repo.name.clone(),
                desc,
                lang,
                url: repo.html_url.clone(),
                files,
            });
        }

        let json_result = serde_json::to_string(&frontend_repos).unwrap_or_else(|_| "[]".to_string());

        *self.cache.write().unwrap() = Some((json_result.clone(), Instant::now()));

        json_result
    }
}