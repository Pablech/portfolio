use futures::StreamExt;
use site::{app::create_router, core::env::EnvSetting, games::{GameHub, GameKind}, repositories::{github::client::GitHub, http::client::HttpC}};
use tokio_tungstenite::tungstenite::Message;

pub async fn wait_piece<S, E>(r: &mut S, piece: &str) -> String
where
    S: futures::Stream<Item = Result<Message, E>> + Unpin,
    E: std::fmt::Debug,
{
    let needle = format!("> {} <", piece);
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let msg = r.next().await
                .expect("stream fechou antes do estado esperado")
                .expect("erro no websocket");
            let txt = msg.to_string();
            if txt.contains(&needle) {
                return txt;
            }
        }
    })
    .await
    .expect("timeout aguardando peça no websocket")
}

pub async fn err_tuple(resp: reqwest::Response, code: u16) -> serde_json::Value {
    assert_eq!(resp.status(), reqwest::StatusCode::from_u16(code).unwrap(),
        "status HTTP deve refletir o código da tupla");
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["code"], code, "corpo deve trazer {code} em code: {body}");
    assert!(body["message"].as_str().is_some_and(|m| !m.is_empty()),
        "message não pode vir vazia — é ela que o terminal imprime: {body}");
    body
}

pub async fn wait_status<S, E>(r: &mut S, status: &str) -> (serde_json::Value, String)
where
    S: futures::Stream<Item = Result<Message, E>> + Unpin,
    E: std::fmt::Debug,
{
    loop {
        let txt = r.next().await
            .expect("stream fechou antes do esperado")
            .expect("erro no websocket")
            .to_string();
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
            if v["status"] == status { return (v, txt); }
        }
    }
}

pub async fn spawn_server(vs_cpu: bool) -> (String, String, String) {
    let env = std::sync::Arc::new(EnvSetting::new());
    let http = HttpC::new(&env);
    let gh = std::sync::Arc::new(GitHub::new(&env, &http));
    let games = std::sync::Arc::new(GameHub::new(3, 4, 2, 1));

    let created = GameKind::Connect4
        .create(&games, Some("alice".to_string()), Some('X'), vs_cpu).unwrap();

    let app = create_router(gh, env, games);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });

    (addr, created.room_id, created.host_token)
}

pub async fn claim(addr: &str, room_id: &str, body: serde_json::Value) -> reqwest::Response {
    reqwest::Client::new()
        .post(format!("http://{}/games/rooms/{}/join", addr, room_id))
        .json(&body)
        .send()
        .await
        .unwrap()
}