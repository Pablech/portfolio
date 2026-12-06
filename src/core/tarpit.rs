//! Scanner tarpit middleware: stalls and deceives hostile probes.
//!
//! Requests classified by [`is_probe`] are treated as automated
//! scanners — but only when routing has already failed (`404`), so
//! every matched route is exempt by construction. On first hit the IP
//! is recorded in [`TarpitState`], the connection is held for a
//! randomized 60–85 s (cost-per-probe, slowloris-style), and a fake
//! PHP-info page is returned to poison scanner result sets. Repeat
//! hits from an already blocked IP get an immediate `503` — no point
//! burning connections on known offenders.
//!
//! Design notes:
//!
//! - Matching is case-insensitive, percent-decoded and tiered: exact
//!   [`SEGMENTS_RAW`] and per-segment [`SUFFIXES_RAW`] for safe broad
//!   patterns, [`SUBSTRINGS_RAW`] for rare fingerprints. Legitimate
//!   URLs (`/app/config-help`, `/admin-notes`) pass through.
//! - `rest_route` query probes are caught explicitly in [`is_probe`].
//! - Because classification runs **after** the router answers, the
//!   whole pattern scan executes exclusively on traffic that is
//!   already a `404` — including probes under nested services
//!   (`/assets/.env`), which a `Router::fallback` would miss.
//! - The decoy page is deliberately fictional; it is a honeypot, not
//!   an API contract.

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rand::Rng;
use tokio::time::{sleep, Duration};

use crate::core::{
    ddos::TarpitState,
    extract::{ip::get_ip, user_agent::get_ua},
};

/// Source of truth: exact path segments that classify a request as a
/// scanner probe.
///
/// A segment matches only when it is *exactly* one of these strings,
/// so e.g. `/admin-login` or `/configure` never trigger the tarpit.
/// Entries may be written in **any order** and freely grouped by
/// section comments: the derived [`PROBES`] static sorts them once at
/// initialization. The only invariant is that every entry must be
/// lowercase, because matching runs against the normalized
/// (lowercased) URI — guarded by the `padroes_raw_sao_todos_lowercase`
/// unit test.
///
/// Covers exposed secret files, agent droppings, credential files,
/// auth panels and framework entry points that this site never serves.
const SEGMENTS_RAW: &[&str] = &[
    // exposed secrets / VCS / cloud dirs
    ".env", ".git", ".ssh", ".aws", ".docker", ".kube",
    // AI-agent droppings
    ".claude", ".codex", ".gemini", ".cursor",
    // macOS / web-server leaks
    ".ds_store", ".htaccess", ".htpasswd",
    // credential files
    ".npmrc", ".netrc", ".pypirc", ".pgpass", ".my.cnf",
    ".dockercfg", ".s3cfg", ".boto", "credentials",
    // auth / admin panels (none exist on this site)
    "admin", "login", "register", "verify", "onboarding",
    // classic PHP / framework entry points
    "phpinfo", "cgi-bin", "actuator", "telescope",
    "_debugbar", "_ignition", "elmah",
    // JVM / Go debug dumps
    "heapdump", "pprof",
    // monitoring endpoints never served here
    "metrics", "server-status",
];

/// Source of truth: per-segment file suffixes that classify a request
/// as a scanner probe.
///
/// Checked with `ends_with` against each path segment, so
/// `wp-config.php`, `backup.sql` and `id_rsa.pem` are caught without
/// blocking the bare words `config`, `sql` or `rsa` anywhere in the
/// path. Any order; lowercase enforced by unit test.
const SUFFIXES_RAW: &[&str] = &[
    ".php", ".exe", ".pem", ".key", ".sql",
    ".bak", ".old", ".orig", ".save", ".swp",
];

/// Source of truth: rare whole-URI fragments that classify a request
/// as a scanner probe wherever they appear.
///
/// Only strings specific enough to never occur in a legitimate URL of
/// this site live here; everything else was promoted to a segment or
/// suffix above. Any order; lowercase enforced by unit test.
const SUBSTRINGS_RAW: &[&str] = &[
    // WordPress / CMS fingerprinting
    "wp-", "xmlrpc", "phpmyadmin",
    // traversal / procfs abuse (catches %2e%2e after decoding)
    "..", "proc/self",
    // deploy / monorepo / IaC configs
    "vercel", "netlify", "fly.toml", "railway",
    "pnpm-lock", "pnpm-workspace", "lerna.json", "nx.json",
    "wrangler.toml", "docker-compose", "dockerrun",
    ".terraform", "tfstate", "tfvars",
    "jenkinsfile", "buildspec", "azure-pipelines",
    // key material and service accounts
    "service-account", "serviceaccount", "id_rsa", "firebase",
    // API discovery / debug surfaces
    "swagger", "openapi", "graphql", "debug/vars", "trace.axd",
    // self-hosted AI / infra dashboards frequently scanned
    "elasticsearch", "nacos", "vault", "litellm", "flowise",
];

/// Match-ready probe data, derived once from the `*_RAW` groups.
///
/// The three tiers keep distinct match semantics (exact / suffix /
/// substring), so they live side by side in one struct instead of one
/// flat array: binary search cannot express `ends_with` or `contains`.
struct ProbeSet {
    /// Exact-match path segments, sorted ascending (byte order) for
    /// `binary_search`. Produced by [`PROBES`]; never re-sorted.
    segments: Vec<&'static str>,
    /// Per-segment file suffixes, checked with `ends_with`.
    suffixes: Vec<&'static str>,
    /// Rare fragments, checked with `contains` against the whole URI.
    substrings: Vec<&'static str>,
}

/// Single entry point the matcher uses — the `*_RAW` consts above are
/// the editable source, this is the only constant [`is_probe`]
/// touches.
///
/// Initialized lazily on the first probe check (or eagerly via
/// [`LazyLock::force`] at startup). Sorting ~90 strings costs a few
/// microseconds, once per process.
static PROBES: LazyLock<ProbeSet> = LazyLock::new(|| ProbeSet {
    segments: {
        let mut v = SEGMENTS_RAW.to_vec();
        v.sort_unstable();
        v.dedup();
        v
    },
    suffixes: SUFFIXES_RAW.to_vec(),
    substrings: SUBSTRINGS_RAW.to_vec(),
});

/// Normalizes a URI for probe matching: percent-decodes and lowercases
/// in a single pass, allocating at most once.
///
/// Fast path: URIs already free of `%` and ASCII uppercase are
/// returned borrowed with zero allocation. Decode-before-lowercase
/// matters — `%41` must become `a`, and a half-decoded `A` would slip
/// through matching. Invalid or truncated escapes are passed through
/// untouched, and non-UTF-8 bytes become replacement characters:
/// good enough for probe fingerprinting, which only needs `..`,
/// `admin`, `.env` and friends to become visible to the matcher.
fn normalize(input: &str) -> Cow<'_, str> {
    let bytes = input.as_bytes();

    // Fast path: nothing to decode or fold — borrow as-is.
    if !bytes
        .iter()
        .any(|&b| b == b'%' || b.is_ascii_uppercase())
    {
        return Cow::Borrowed(input);
    }

    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 3 <= bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(byte) = hex {
                // Lowercase the decoded byte in the same pass.
                out.push(byte.to_ascii_lowercase());
                i += 3;
                continue;
            }
        }
        out.push(bytes[i].to_ascii_lowercase());
        i += 1;
    }

    // URIs are ASCII; `lossy` only defends against malformed input.
    String::from_utf8_lossy(&out).into_owned().into()
}

/// Classifies a raw `path_and_query` string as a scanner probe.
///
/// Percent-decodes and lowercases via [`normalize`] (single pass, at
/// most one allocation), then applies the tiers from [`PROBES`]:
/// binary-searched exact segments and per-segment suffixes against
/// path segments, rare substrings against the whole URI, plus the
/// `rest_route` query-string probe. Returns `true` when the request
/// should be tarpitted.
fn is_probe(path_and_query: &str) -> bool {
    let decoded = normalize(path_and_query);
    let (path, query) = decoded
        .split_once('?')
        .unwrap_or((decoded.as_ref(), ""));
    let probes = &*PROBES;

    let seg_hit = path.split('/').any(|seg| {
        probes.segments.binary_search(&seg).is_ok()
            || probes.suffixes.iter().any(|sfx| seg.ends_with(sfx))
    });
    let substr_hit = probes
        .substrings
        .iter()
        .any(|frag| decoded.contains(frag));
    let query_hit = query.contains("rest_route");

    seg_hit || substr_hit || query_hit
}

/// Middleware that traps scanner probes on **unmatched routes only**.
///
/// Behaviour by case:
///
/// 1. Non-probe request: passes through untouched; the probe check
///    never runs — only the response status is inspected.
/// 2. Unmatched (`404`) request whose URI is classified by
///    [`is_probe`]: on first hit the IP is recorded in
///    [`TarpitState`], the connection sleeps 60–85 s, then responds
///    `200 OK` with a fake phpinfo page.
/// 3. Probe from an **already blocked** IP: responds `503`
///    immediately, no sleep — the attacker already paid once.
///
/// Because every real route is exempt by definition, the ~85-pattern
/// scan runs exclusively on traffic that is already a `404` —
/// including probes under nested services (`/assets/.env`), which a
/// `Router::fallback` would miss.
///
/// The blocking decision uses [`get_ip`]; requests whose IP cannot be
/// determined (`"unknown"`, typically direct local traffic bypassing
/// the proxy) are stalled but never recorded, so a spoofed-internal
/// request cannot poison the blocklist.
pub async fn tarpit_scanners(
    State(tarpit): State<Arc<TarpitState>>,
    req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    // Captured before the request is consumed by `next.run`.
    let path_and_query = req
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str().to_owned())
        .unwrap_or_else(|| req.uri().path().to_owned());
    let ip = get_ip(&req);
    let ua = get_ua(&req);

    let resp = next.run(req).await;

    // Real routes can't be probes — bail early on any matched route.
    if resp.status() != StatusCode::NOT_FOUND || !is_probe(&path_and_query) {
        return resp;
    }

    if ip != "unknown" {
        if tarpit.is_blocked(&ip) {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        tarpit.block(&ip);
    }

    // Randomized window: prevents scanners from tuning timeouts to a
    // fixed stall duration.
    let delay_seconds = rand::thread_rng().gen_range(60..=85);
    tracing::warn!(
        "TARPIT: Scanner ip={} status=200 delay={} path={} user-agent={}",
        ip, delay_seconds, path_and_query, ua,
    );

    sleep(Duration::from_secs(delay_seconds)).await;

    let fake_phpinfo = r#"<!DOCTYPE html>
        <html><body>
        <table border='1'><tr><th>PHP Version</th><td>8.2.14</td></tr>
        <tr><th>System</th><td>KGB 5.15.0-generic-fuck-u-puto</td></tr>
        </table>
        </body></html>"#;

    (StatusCode::OK, [("content-type", "text/html")], fake_phpinfo).into_response()
}

