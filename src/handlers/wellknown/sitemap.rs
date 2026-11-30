//! `sitemap.xml` generation from a static route table.
//!
//! The route table mirrors the sitemap-relevant subset of
//! [`crate::handlers::structs::SiteKind`]; `lastmod` values are **real
//! content-change dates maintained by hand**, deliberately not
//! `Utc::now()` at build time — a sitemap claiming daily modifications
//! for unchanged content trains crawlers to distrust it.
//!
//! Adding a new indexable page = one row in the table. The XML skeleton
//! is minimal by design (only `loc` + `lastmod`; no `changefreq`/
//! `priority`, which search engines largely ignore).

use std::{sync::LazyLock, fmt::Write as _};

/// One sitemap entry: absolute URL plus its last real content change.
struct SitemapRoute {
    loc: &'static str,
    lastmod: &'static str,
}

/// Rendered `sitemap.xml`, generated once on first access.
pub static SITEMAP_XML: LazyLock<String> = LazyLock::new(|| {
    let routes = [
        SitemapRoute { loc: "https://pablech-dev.com/",            lastmod: "2026-11-28" },
        SitemapRoute { loc: "https://pablech-dev.com/app/about",   lastmod: "2026-11-28" },
        SitemapRoute { loc: "https://pablech-dev.com/app/github",  lastmod: "2026-11-17" },
        SitemapRoute { loc: "https://pablech-dev.com/app/resume",  lastmod: "2026-11-16" },
        SitemapRoute { loc: "https://pablech-dev.com/app/links",   lastmod: "2026-11-28" },
    ];

    let mut xml = String::with_capacity(512);
    xml.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>
    <urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#);

    for route in routes {
        // `write!` into a `String` cannot fail; expect documents that.
        write!(xml, r#"
    <url>
        <loc>{}</loc>
        <lastmod>{}</lastmod>
    </url>"#,
            route.loc, route.lastmod
        ).expect("write em String");
    }

    xml.push_str("\n</urlset>");
    xml
});