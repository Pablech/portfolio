//! Environment-backed configuration loaded once at startup.
//!
//! [`EnvSetting::new`] is strict by design: the process refuses to start
//! with missing or malformed required variables. Optional knobs
//! ([`EnvSetting::max_retries`], [`EnvSetting::request_timeout`]) fall
//! back to sane defaults instead, so deployments without them still boot.
//!
//! Secrets (tokens, SMTP credentials) live here and must never be logged
//! — `Debug` is derived for diagnostics but the struct is not printed
//! anywhere in production paths.

use std::env;
use tracing::error;

/// All runtime configuration, sourced from a `.env` file at the project
/// root plus the process environment.
///
/// Required variables abort startup when absent; timing variables parse
/// as base-10 integers and panic with an explanatory message on bad
/// input. Field names map 1:1 to environment variable names listed in
/// each field's docs.
#[derive(Debug, Clone)]
pub struct EnvSetting {
    /// `GIT_TOKEN` — GitHub personal access token for live content fetches.
    pub git_token: String,
    /// `USER_AGENT` — User-Agent sent on outbound HTTP requests.
    pub user_agent: String,
    /// `GIT_USER_NAME` — GitHub account whose repositories feed the site.
    pub user_name: String,
    /// `MAX_RETRIES` (optional, default 3) — outbound retry budget.
    pub max_retries: u32,
    /// `REQUEST_TIMEOUT` (optional, default 10s) — outbound HTTP timeout.
    pub request_timeout: u64,
    /// `URL` — upstream base URL for outbound clients.
    pub url: String,
    /// `TOKEN_SMTP` — SMTP password/app token for the contact form.
    pub token_smtp: String,
    /// `USER_SMTP` — SMTP username.
    pub user_smtp: String,
    /// `SERVER_SMTP` — SMTP server hostname.
    pub server_smtp: String,
    /// `PORT_SMTP` — SMTP port, kept as string to pass through verbatim.
    pub port_smtp: String,
    /// `PORT` — TCP port the server binds to.
    pub port: String,
    /// `HOST` — bind address (IP or hostname).
    pub host: String,
    /// `REAP_GRACE` (minutes) — grace before an accidental disconnect
    /// loses its seat in a game room. Converted to `Duration` by
    /// [`crate::games::GameHub::new`].
    pub reap_grace: u64,
    /// `ORPHAN_TTL` (minutes) — how long a never-connected room survives.
    pub orphan_ttl: u64,
    /// `SEAT_GRACE` (minutes) — seat reservation window for accidental
    /// disconnects and idle-turn detection.
    pub seat_grace: u64,
    /// `REMATCH_TIMEOUT` (minutes) — rematch voting window before
    /// non-voters are ejected.
    pub rematch_timeout: u64,
}

impl Default for EnvSetting {
    /// Equivalent to [`EnvSetting::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl EnvSetting {
    /// Loads configuration, failing fast on anything unusable.
    ///
    /// Reads `.env` (via `dotenvy`), then pulls every required variable
    /// through a shared closure that records missing keys instead of
    /// exiting on the first one — so a misconfigured deployment reports
    /// *all* problems in a single error line.
    ///
    /// # Panics
    ///
    /// Panics if `.env` cannot be located, or if any timing variable
    /// (`REAP_GRACE`, `ORPHAN_TTL`, `SEAT_GRACE`, `REMATCH_TIMEOUT`)
    /// is present but not a valid base-10 integer.
    ///
    /// Exits the process with status 1 when any required variable is
    /// missing or empty.
    pub fn new() -> Self {
        let _ = dotenvy::dotenv().expect(".env não encontrado");
        let mut missing_vars = Vec::new();

        // Closure keeps a single missing-variables report instead of
        // failing on the first absent key.
        let mut get_required = |key: &str| -> String {
            match env::var(key).map(|s| s.trim().to_string()) {
                Ok(val) if !val.is_empty() => val, _ => {
                    missing_vars.push(key.to_string());
                    String::new()
                }
            }
        };

        let git_token = get_required("GIT_TOKEN");
        let user_agent = get_required("USER_AGENT");
        let url = get_required("URL");
        let user_name = get_required("GIT_USER_NAME");
        let token_smtp = get_required("TOKEN_SMTP");
        let user_smtp = get_required("USER_SMTP");
        let server_smtp = get_required("SERVER_SMTP");
        let port_smtp = get_required("PORT_SMTP");
        let port = get_required("PORT");
        let host = get_required("HOST");
        let reap_grace = get_required("REAP_GRACE")
            .parse::<u64>().expect("reap_grace deve ser na base 10");
        let orphan_ttl = get_required("ORPHAN_TTL")
            .parse::<u64>().expect("orphan_ttl deve ser na base 10");
        let seat_grace = get_required("SEAT_GRACE")
            .parse::<u64>().expect("seat_grace deve ser na base 10");
        let rematch_timeout = get_required("REMATCH_TIMEOUT")
            .parse::<u64>().expect("rematch_timeout deve ser na base 10");

        if !missing_vars.is_empty() {
            error!("Variáveis de ambiente ausentes: {}", missing_vars.join(", ").to_uppercase());
            std::process::exit(1);
        }

        let max_retries = env::var("MAX_RETRIES")
            .unwrap_or_else(|_| "3".to_string()).parse::<u32>().unwrap_or(3);
        let request_timeout = env::var("REQUEST_TIMEOUT")
            .unwrap_or_else(|_| "10".to_string()).parse::<u64>().unwrap_or(10);

        Self {
            git_token, user_agent, user_name, max_retries, request_timeout, url,
            token_smtp, user_smtp, server_smtp, port_smtp,
            port, host, reap_grace, orphan_ttl, seat_grace, rematch_timeout,
        }
    }
}