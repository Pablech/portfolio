use std::{sync::LazyLock, fmt::Write as _};

struct SitemapRoute {
    loc: &'static str,
    lastmod: &'static str,
}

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