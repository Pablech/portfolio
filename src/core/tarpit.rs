//! Scanner tarpit middleware: stalls and deceives hostile probes.
//!
//! Requests whose path matches any [`PROBE_PATTERNS`] entry are treated
//! as automated scanners. On first hit the IP is recorded in
//! [`TarpitState`], the connection is held for a randomized 60–85 s
//! (cost-per-probe, slowloris-style), and a fake PHP-info page is
//! returned to poison scanner result sets. Repeat hits from an already
//! blocked IP get an immediate `503` — no point burning connections on
//! known offenders.
//!
//! Design notes:
//!
//! - Patterns match `path_and_query`, so `?rest_route=...` variants are
//!   caught too. The list is intentionally broad; false positives cost
//!   little because legitimate URLs never resemble these fragments.
//! - The decoy page is deliberately fictional; it is a honeypot, not an
//!   API contract.
//! - Refactor pending (tracked separately): pattern matching and the
//!   response payload are due for restructuring — these docs describe
//!   current behaviour, not the future shape.

use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use tokio::time::{sleep, Duration};
use rand::Rng;

use crate::core::{
    ddos::TarpitState,
    extract::{
        user_agent::get_ua,
        ip::get_ip,
    },
};

/// Path fragments that classify a request as a scanner probe.
///
/// Covers exposed secret/config files, CMS/PHP entry points, CI configs,
/// admin panels, debug endpoints, AI-agent droppings and cloud-service
/// fingerprints. Kept as a flat `&[&str]` for zero-cost `contains` scans.
const PROBE_PATTERNS: &[&str] = &[
    ".php", "phpinfo", "wp-", ".env", ".git", ".exe",
    "config", ".md", "?rest_", "login", "register",
    "onboarding", "verify", ".pem", ".key", "-bin",
    "vercel", "netlify", "fly", "railway", "pnpm-",
    "lerna", "nx.", "php", "admin", ".sql", ".ssh",
    ".aws", "credentials", "service-account", "firebase", ".htpasswd",
    ".npmrc", ".netrc", ".pypirc", ".pgpass", ".my.cnf",
    ".DS_Store", ".dockercfg", ".boto", ".s3cfg",
    "docker-compose", "Dockerrun", ".terraform", "tfstate", "tfvars",
    "Jenkinsfile", "buildspec", "azure-pipelines", "wrangler",
    "actuator", "heapdump", "pprof", "debug/vars", "server-status",
    "_debugbar", "_ignition", "telescope", "trace.axd", "elmah",
    "swagger", "openapi", "graphql", "metrics",
    "elasticsearch", "nacos", "vault", "litellm", "flowise",
    "serviceaccount", "proc/self", "cgi-bin",
    ".claude", ".codex", ".gemini", ".cursor",
];

/// Middleware that intercepts scanner probes and traps them.
///
/// Behaviour by case:
///
/// 1. Probe from a **new** IP: registers the IP in [`TarpitState`],
///    sleeps 60–85 s (randomized so scanners cannot calibrate against a
///    fixed delay), then responds `200 OK` with a fake phpinfo page.
/// 2. Probe from an **already blocked** IP: responds `503` immediately,
///    no sleep — the attacker already paid once.
/// 3. Non-probe request: passes through untouched.
///
/// The blocking decision uses [`get_ip`]; requests whose IP cannot be
/// determined (`"unknown"`, typically direct local traffic bypassing the
/// proxy) are stalled but never recorded, so a spoofed-internal request
/// cannot poison the blocklist.
pub async fn tarpit_scanners(
    State(tarpit): State<Arc<TarpitState>>,
    req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let uri = req.uri();
    let path_and_query = uri.path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or_else(|| uri.path());

    let is_probe = PROBE_PATTERNS.iter().any(|&pattern| path_and_query.contains(pattern));

    if is_probe {
        let ip = get_ip(&req);
        let ua = get_ua(&req);

        if ip != "unknown" {
            if tarpit.is_blocked(&ip) {
                let sc_u = StatusCode::SERVICE_UNAVAILABLE;
                return sc_u.into_response();
            }

            tarpit.block(&ip);
        }

        // Randomized window: prevents scanners from tuning timeouts to a
        // fixed stall duration.
        let delay_seconds = rand::thread_rng().gen_range(60..=85);
        let sc_ok = StatusCode::OK;
        tracing::warn!(
            "TARPIT: Scanner ip={} status={} delay={} path={} user-agent={}",
            ip, sc_ok, delay_seconds, path_and_query, ua,
        );

        sleep(Duration::from_secs(delay_seconds)).await;

        let fake_phpinfo = r#"<!DOCTYPE html>
            <html><body>
            <table border='1'><tr><th>PHP Version</th><td>8.2.14</td></tr>
            <tr><th>System</th><td>KGB 5.15.0-generic-fuck-u-puto</td></tr>
            </table>
            </body></html>"#;

        return (sc_ok, [("content-type", "text/html")], fake_phpinfo).into_response();
    }

    next.run(req).await
}