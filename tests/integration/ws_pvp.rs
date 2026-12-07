use futures::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use serde_json::json;

use crate::common::ws::{claim, wait_piece, wait_status, err_tuple, spawn_server};

#[tokio::test]
async fn pvp_broadcast_entrega_para_os_dois() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, serde_json::json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let seat: serde_json::Value = resp.json().await.unwrap();
    let t2 = seat["token"].as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)).await.unwrap();
    let (s2, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t2)).await.unwrap();
    let (mut w1, mut r1) = s1.split();
    let (mut w2, mut r2) = s2.split();

    let j1 = r1.next().await.unwrap().unwrap().to_string();
    let j2 = r2.next().await.unwrap().unwrap().to_string();
    assert!(j1.contains("\"joined\""), "host recebeu Joined: {j1}");
    assert!(j2.contains("bob"), "guest entrou com o nome do claim: {j2}");

    w1.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"4"}}}}"#, t1))).await.unwrap();

    let st1 = wait_piece(&mut r1, "X").await;
    let st2 = wait_piece(&mut r2, "X").await;
    assert_eq!(st1, st2, "ambos veem o MESMO estado");

    w2.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"1"}}}}"#, t2))).await.unwrap();

    let st2n = wait_piece(&mut r2, "&").await;
    let st1n = wait_piece(&mut r1, "&").await;
    assert_eq!(st1n, st2n, "estados idênticos após a 2ª jogada");
}

#[tokio::test]
async fn join_room_claim_valido_e_atrasado_fica_fora() {
    let (addr, room_id, _t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, serde_json::json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let seat: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(seat["joined"], "bob");
    assert_eq!(seat["room_id"], room_id);
    assert!(seat["token"].as_str().is_some_and(|t| !t.is_empty()), "token veio");

    let e = err_tuple(claim(&addr, &room_id, serde_json::json!({})).await, 403).await;
    assert!(e["message"].as_str().unwrap().contains("sala") || e["message"].as_str().unwrap().contains("cheia"),
        "mensagem humana útil: {e}");

    let token = seat["token"].as_str().unwrap().to_string();
    let (s, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, token)).await.unwrap();
    let (_w, mut r) = s.split();
    let first = r.next().await.unwrap().unwrap().to_string();
    assert!(first.contains("bob"), "WS aceitou o assento claimeado: {first}");
}


#[tokio::test]
async fn join_room_figura_em_uso_nao_ocupa_assento() {
    let (addr, room_id, _t1) = spawn_server(false).await;

    let e = err_tuple(claim(&addr, &room_id, json!({"name": "clonado", "fig": "X"})).await, 422).await;
    assert!(e["message"].as_str().unwrap().contains("figura"), "{e}");

    let resp = claim(&addr, &room_id, serde_json::json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let seat: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(seat["joined"], "bob", "transação: nada foi escrito no claim recusado");
}

#[tokio::test]
async fn join_room_vs_cpu_nao_tem_assento() {
    let (addr, room_id, _t1) = spawn_server(true).await;

    let e = err_tuple(claim(&addr, &room_id, json!({"name": "intruso"})).await, 403).await;
    assert!(e["message"].as_str().unwrap().contains("CPU") || e["message"].as_str().unwrap().contains("cheia"), "{e}");
}

#[tokio::test]
async fn chat_chega_pros_dois_e_nao_vaza_token() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, serde_json::json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let seat: serde_json::Value = resp.json().await.unwrap();
    let t2 = seat["token"].as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)).await.unwrap();
    let (s2, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t2)).await.unwrap();
    let (mut w1, mut r1) = s1.split();
    let (mut w2, mut r2) = s2.split();

    let (_, _) = wait_status(&mut r1, "joined").await;
    let (_, _) = wait_status(&mut r2, "joined").await;

    w1.send(Message::text(format!(
        r#"{{"action":"chat","data":{{"token":"{}","text":"  boa jogada!  "}}}}"#, t1))).await.unwrap();

    let (v1, c1) = wait_status(&mut r1, "chat").await;
    let (v2, c2) = wait_status(&mut r2, "chat").await;

    assert_eq!(v1, v2, "ambos recebem o mesmo chat");
    assert_eq!(v1["author"], "alice", "author é o nome, não o token");
    assert_eq!(v1["text"], "boa jogada!", "texto trimado");
    assert!(!c1.contains(&t1), "token de alice NÃO pode vazar: {c1}");
    assert!(!c2.contains(&t1), "token de alice NÃO pode vazar pro guest: {c2}");

    w2.send(Message::text(r#"{"action":"chat","data":{"token":"golpista","text":"oi?"}}"#.to_string())).await.unwrap();
    let (ev, _) = wait_status(&mut r2, "error").await;
    assert_eq!(ev["code"], 403, "token inválido é ErrorJoin -> 403");
    assert!(ev["message"].as_str().unwrap_or("").contains("token"));

    w2.send(Message::text(format!(
        r#"{{"action":"chat","data":{{"token":"{}","text":"beleza"}}}}"#, t2))).await.unwrap();
    let (v1b, _) = wait_status(&mut r1, "chat").await;
    let (v2b, _) = wait_status(&mut r2, "chat").await;
    assert_eq!(v1b["author"], "bob", "próximo chat é do bob — o inválido não entrou no canal");
    assert_eq!(v1b, v2b);
}

#[tokio::test]
async fn ws_sem_token_ou_invalido_e_rejeitado_com_401() {
    let (addr, room_id, _t1) = spawn_server(false).await;

    let err_no_token = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}", addr, room_id)
    ).await.unwrap_err();

    match err_no_token {
        tokio_tungstenite::tungstenite::Error::Http(resp) => {
            assert_eq!(resp.status(), 401);
        }
        other => panic!("esperado HTTP 401 sem token, veio: {:?}", other),
    }

    let err_bad_token = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token=invalido", addr, room_id)
    ).await.unwrap_err();

    match err_bad_token {
        tokio_tungstenite::tungstenite::Error::Http(resp) => {
            assert_eq!(resp.status(), 401);
        }
        other => panic!("esperado HTTP 401 com token inválido, veio: {:?}", other),
    }
}

#[tokio::test]
async fn req_id_vai_apenas_para_quem_executou_a_jogada() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let t2 = resp.json::<serde_json::Value>().await.unwrap()["token"]
        .as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)
    ).await.unwrap();
    let (s2, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t2)
    ).await.unwrap();

    let (mut w1, mut r1) = s1.split();
    let (_w2, mut r2) = s2.split();

    let _ = r1.next().await;
    let _ = r2.next().await;

    w1.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"4","req_id":"req-99"}}}}"#,
        t1
    ))).await.unwrap();

    let st1 = wait_piece(&mut r1, "X").await;
    let st2 = wait_piece(&mut r2, "X").await;

    let v1: serde_json::Value = serde_json::from_str(&st1).unwrap();
    let v2: serde_json::Value = serde_json::from_str(&st2).unwrap();

    assert_eq!(v1["req_id"], "req-99");
    assert!(v2["req_id"].is_null(), "outro assento não deve receber req_id do ator: {v2}");
}

#[tokio::test]
async fn play_com_token_de_outro_assento_e_recusado() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let t2 = resp.json::<serde_json::Value>().await.unwrap()["token"]
        .as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)).await.unwrap();
    let (s2, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t2)).await.unwrap();
    let (mut w1, mut r1) = s1.split();
    let (mut w2, mut r2) = s2.split();

    w2.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"4"}}}}"#, t1))).await.unwrap();

    let (ev, _) = wait_status(&mut r2, "error").await;
    assert_eq!(ev["code"], 403, "token de outro assento é ErrorJoin: {ev}");
    assert!(ev["message"].as_str().unwrap_or("").contains("token"), "{ev}");

    w1.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"4"}}}}"#, t1))).await.unwrap();

    let st1 = wait_piece(&mut r1, "X").await;
    let st2 = wait_piece(&mut r2, "X").await;
    assert_eq!(st1, st2, "nada foi mutado pela tentativa fraudulenta");
}

#[tokio::test]
async fn req_id_de_outro_assento_nao_devolve_estado_cacheado() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let t2 = resp.json::<serde_json::Value>().await.unwrap()["token"]
        .as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)).await.unwrap();
    let (s2, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t2)).await.unwrap();
    let (mut w1, mut r1) = s1.split();
    let (mut w2, mut r2) = s2.split();

    w1.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"4","req_id":"mesma-req"}}}}"#, t1))).await.unwrap();
    let _ = wait_piece(&mut r1, "X").await;
    let _ = wait_piece(&mut r2, "X").await;

    w2.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"2","req_id":"mesma-req"}}}}"#, t2))).await.unwrap();

    let st_bob = wait_piece(&mut r2, "&").await;
    assert!(st_bob.contains("&"), "bob jogou de verdade (Fresh), não replay da alice: {st_bob}");
    let _ = wait_piece(&mut r1, "&").await;
}

#[tokio::test]
async fn replay_do_proprio_req_id_mantem_idempotencia() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let _t2 = resp.json::<serde_json::Value>().await.unwrap()["token"]
        .as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)).await.unwrap();
    let (mut w1, mut r1) = s1.split();

    w1.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"4","req_id":"dup"}}}}"#, t1))).await.unwrap();
    let st1a = wait_piece(&mut r1, "X").await;

    w1.send(Message::text(format!(
        r#"{{"action":"play","data":{{"token":"{}","input":"7","req_id":"dup"}}}}"#, t1))).await.unwrap();
    let st1b = wait_piece(&mut r1, "X").await;

    let va: serde_json::Value = serde_json::from_str(&st1a).unwrap();
    let vb: serde_json::Value = serde_json::from_str(&st1b).unwrap();
    assert_eq!(va["state"], vb["state"], "replay devolve exatamente o estado cacheado");
    assert_eq!(vb["req_id"], "dup");
}

#[tokio::test]
async fn req_id_de_join_de_outro_assento_nao_devolve_join_cacheado() {
    let (addr, room_id, t1) = spawn_server(false).await;

    let resp = claim(&addr, &room_id, json!({"name": "bob", "fig": "&"})).await;
    assert_eq!(resp.status(), 200);
    let t2 = resp.json::<serde_json::Value>().await.unwrap()["token"]
        .as_str().unwrap().to_string();

    let (s1, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t1)).await.unwrap();
    let (s2, _) = tokio_tungstenite::connect_async(
        format!("ws://{}/games/ws/{}?token={}", addr, room_id, t2)).await.unwrap();
    let (mut w1, mut r1) = s1.split();
    let (mut w2, mut r2) = s2.split();

    w1.send(Message::text(format!(
        r#"{{"action":"join","data":{{"token":"{}","req_id":"j-1"}}}}"#, t1))).await.unwrap();
    let _ = wait_status(&mut r1, "joined").await;

    w2.send(Message::text(format!(
        r#"{{"action":"join","data":{{"token":"{}","req_id":"j-1"}}}}"#, t2))).await.unwrap();
    let (v, _) = wait_status(&mut r2, "joined").await;
    assert_eq!(v["name"], "bob", "join do bob devolveu o nome errado: {v}");
}