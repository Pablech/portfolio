//! RFC 9116 `security.txt` generation.
//!
//! Unlike the other discovery files, this one is *computed*, not
//! embedded: the `Expires` field must carry a real forward date, and
//! hardcoding one would let the file silently go stale. The value is
//! fixed at **first access** and lives for the process — 90 days from
//! process start (or restart), matching the operational reality that a
//! redeploy refreshes content anyway.
//!
//! Consequence worth knowing: a long-lived process (months without
//! restart) will eventually serve an `Expires` in the past. Restarting
//! the service renews it. If that ever becomes a problem, the fix is
//! re-computing periodically or rotating at the proxy layer — not
//! tightening the constant here.

use std::sync::LazyLock;
use chrono::{Duration, Utc};

/// `security.txt` content, generated once on first access.
///
/// Declares the security contact (plain email — no PGP/encryption field,
/// matching the deployed contact workflow), the 90-day expiry window
/// recommended practice for the RFC, and preferred response languages.
pub static SECURITY_TXT: LazyLock<String> = LazyLock::new(|| {
    let expires = (Utc::now() + Duration::days(90)).format("%Y-%m-%dT%H:%M:%S.000Z");
    format!(
        "Contact: contato@pablech-dev.com\n\
         Expires: {}\n\
         Preferred-Languages: pt, en, es\n",
        expires
    )
});