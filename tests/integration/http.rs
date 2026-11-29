use axum::http::StatusCode;
use serde_json::Value;

use crate::common::http::{make_app, get, body_str,cc, ct};


#[tokio::test]
async fn app_output_kinds() {
    let app = make_app();

    for path in ["/app/help_os", "/app/help_games", "/app/about", "/app/keys"] {
        let res = get(app.clone(), path).await;
        assert_eq!(res.status(), StatusCode::OK, "{path} deveria ser 200");
        assert!(ct(&res).contains("application/json"), "{path}: content-type json");
        assert_eq!(cc(&res), "no-store", "{path}: política global de cache");

        let body = body_str(res).await;
        let json: Value = serde_json::from_str(&body)
            .unwrap_or_else(|e| panic!("{path}: envelope inválido: {e}"));
        let output = json["output"].as_str()
            .unwrap_or_else(|| panic!("{path}: envelope sem campo 'output'"));
        assert!(!output.trim().is_empty(), "{path}: output vazio");
    }
}


#[tokio::test]
async fn app_links_raw_json() {
    let app = make_app();
    let res = get(app.clone(), "/app/links").await;

    assert_eq!(res.status(), StatusCode::OK);
    assert!(ct(&res).contains("application/json"));
    
    let body = body_str(res).await;
    let json: Value = serde_json::from_str(&body).expect("links deveria ser JSON válido");
    assert!(json.is_array(), "links deveria ser array cru");
    assert!(json.as_array().unwrap().iter().all(|l| l["url"].is_string()));
}

#[tokio::test]
async fn app_resume_pdf_bytes() {
    let app = make_app();
    let res = get(app.clone(), "/app/resume").await;

    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(ct(&res), "application/pdf");
    assert_eq!(cc(&res), "no-store", "resume agora segue política global");
    assert!(res.headers().get("content-disposition").is_some());

    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert!(bytes.starts_with(b"%PDF"), "resume deveria começar com %PDF");
}


#[tokio::test]
async fn app_kind_desconhecido_404() {
    let app = make_app();
    let res = get(app, "/app/nao_existe").await;

    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let body = body_str(res).await;
    let json: Value = serde_json::from_str(&body)
        .expect("404 deveria ter corpo JSON estruturado");
    assert!(
        json["output"].as_str().unwrap().contains("nao_existe"),
        "mensagem de erro deveria citar o kind pedido"
    );
}

#[tokio::test]
async fn assets_cacheam() {
    let app = make_app();
    let res = get(app, "/assets/css/main.css").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(cc(&res), "public, max-age=3600", "assets: política própria de cache");
}


#[tokio::test]
async fn paths_antigos_mortos() {
    let app = make_app();

    for path in [
        "/api/help/os",
        "/api/help/games",
        "/api/about",
        "/api/keys",
        "/api/links",
        "/api/resume",
        "/api/github",
    ] {
        let res = get(app.clone(), path).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{path} deveria ter sido cortado");
    }
}


#[tokio::test]
async fn wellknowns_canonicos() {
    let app = make_app();

    let res = get(app.clone(), "/robots.txt").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(ct(&res).contains("text/plain"));
    let body = body_str(res).await;
    assert!(body.contains("User-agent"), "robots sem User-agent");

    let res = get(app.clone(), "/.well-known/security.txt").await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_str(res).await;
    assert!(body.contains("Contact:"), "security.txt sem Contact");
    assert!(body.contains("Expires:"), "security.txt sem Expires");

    let res = get(app.clone(), "/sitemap.xml").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(ct(&res).contains("application/xml"));
    let body = body_str(res).await;
    assert!(body.contains("<urlset"), "sitemap sem urlset");

    let res = get(app.clone(), "/llms.txt").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(ct(&res).contains("text/plain"));
    let body = body_str(res).await;
    assert!(body.contains("Pablech-dev"));

    let res = get(app, "/favicon.ico").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(ct(&res).contains("image/x-icon"));
    assert_eq!(cc(&res), "no-store", "política global de cache");
}


#[tokio::test]
async fn app_github_vivo() {
    let app = make_app();
    let res = get(app, "/app/github").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(cc(&res).contains("no-store"), "github é vivo: no-store");
}