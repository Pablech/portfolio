use std::time::{Duration, Instant};

use site::games::{ExpiredRematch, GameError, GameLogic, GameState, MoveOutcome, PlayResult, RoomHandle};

use crate::common::room::{room, room_opts, HiddenMockGame, TOK_P1, TOK_P2};

#[tokio::test]
async fn turno_e_token_validos() {
    let room = room(HiddenMockGame::new());

    let err = room.play(TOK_P2, "0", None).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorMove(ref m) if m.contains("turno")));

    let err = room.play("token-falso", "0", None).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorJoin(_)));

    let info = room.join(TOK_P2, None).await.unwrap();
    let GameState::JoinInfo { joined, room_id, .. } = info else {
        panic!("join deveria devolver JoinInfo");
    };
    assert_eq!(joined, "bob");
    assert_eq!(room_id, "testroom");
}

#[tokio::test]
async fn partida_encerrada_rejeita_jogadas() {
    let room = room_opts(HiddenMockGame::new(), true);
    let err = room.play(TOK_P1, "0", None).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorMove(ref m) if m.contains("partida encerrada")));
}

#[tokio::test]
async fn test_idempotencia_request_cache() {
    let room = room(HiddenMockGame::new());

    let st1 = match room.play(TOK_P1, "0", Some("req-1")).await.unwrap() {
        PlayResult::Fresh(GameState::State(
            MoveOutcome::Continue { next_player, .. }
        )) => next_player,
        other => panic!("primeira deve ser Fresh+Continue: {:?}", other),
    };
    assert_eq!(st1, "bob");

    let st2 = match room.play(TOK_P1, "0", Some("req-1")).await.unwrap() {
        PlayResult::Replayed(GameState::State(
            MoveOutcome::Continue { next_player, .. }
        )) => next_player,
        other => panic!("retry deve ser Replayed: {:?}", other),
    };
    assert_eq!(st2, "bob", "replay devolve o estado cacheado");

    let err = room.play(TOK_P1, "0", Some("req-2")).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorMove(ref m) if m.contains("turno")), "{:?}", err);

    let st3 = match room.play(TOK_P2, "0", Some("req-3")).await.unwrap() {
        PlayResult::Fresh(GameState::State(
            MoveOutcome::Continue { next_player, .. }
        )) => next_player,
        other => panic!("req_id de erro não pode estar cacheado: {:?}", other),
    };
    assert_eq!(st3, "alice");
}

#[tokio::test]
async fn chat_valida_vazio_tamanho_e_rate_limit() {
    let room = room(HiddenMockGame::new());

    let err_empty = room.chat(TOK_P1, "   ").await.unwrap_err();
    assert!(matches!(err_empty, GameError::ErrorValidation(_)));

    let long_msg = "a".repeat(241);
    let err_long = room.chat(TOK_P1, &long_msg).await.unwrap_err();
    assert!(matches!(err_long, GameError::ErrorValidation(_)));

    assert_eq!(room.chat(TOK_P1, "oi").await.unwrap(), "alice");

    let err_rate = room.chat(TOK_P1, "de novo").await.unwrap_err();
    assert!(matches!(err_rate, GameError::ErrorValidation(ref m) if m.contains("rate limit")));
}

#[test]
fn build_agents_monta_o_que_se_espera() {
    use site::games::{AgentKind, registry::build_agents};

    let agents = build_agents(Some("alice".to_string()), Some('X'), true, 2);
    assert_eq!(agents.len(), 2);
    assert!(matches!(agents[0].kind, AgentKind::Human));
    assert!(agents[0].token.is_some(), "host sempre tem token");
    assert!(matches!(agents[1].kind, AgentKind::Cpu));
    assert!(agents[1].token.is_none(), "CPU não tem token (nunca teve)");
    assert_ne!(agents[1].fig, 'X', "CPU não pode herdar a figura do host");
    assert_eq!(agents[1].name, "Player 2", "assento pendente nasce com default posicional");

    let agents = build_agents(Some("outro".to_string()), Some('O'), false, 2);
    assert!(matches!(agents[1].kind, AgentKind::Human));
    assert!(agents[1].token.is_none(), "p2 nasce SEM token: assento vem do claim");

    let agents = build_agents(Some("lara".to_string()), Some('O'), true, 2);
    assert_ne!(agents[1].fig, 'O', "default posicional precisa ceder quando host ocupa a figura");
}

#[test]
fn as_tuple_e_o_mapa_variante_codigo() {
    assert_eq!(GameError::ErrorMove("x".into()).as_tuple(), (409, "x"));
    assert_eq!(GameError::ErrorJoin("t".into()).as_tuple(), (403, "t"));
    assert_eq!(GameError::ErrorValidation("v".into()).as_tuple(), (422, "v"));
}

#[test]
fn for_seat_modo_compartilhado_entrega_uma_string_para_todos() {
    let st = GameState::State(MoveOutcome::Continue {
        output: vec!["TABULEIRO_UNICO".into()],
        next_player: "bob".into(),
    });

    let GameState::State(MoveOutcome::Continue { output: o0, .. }) = st.for_seat(0) else {
        panic!("esperado Continue para seat 0");
    };
    let GameState::State(MoveOutcome::Continue { output: o1, .. }) = st.for_seat(1) else {
        panic!("esperado Continue para seat 1");
    };
    assert_eq!(o0, o1, "modo compartilhado: visão única");
}

#[test]
fn for_seat_modo_assimetrico_isola_visao_por_assento() {
    let st = GameState::State(MoveOutcome::Continue {
        output: vec!["SEGREDO_0".into(), "SEGREDO_1".into()],
        next_player: "alice".into(),
    });

    let GameState::State(MoveOutcome::Continue { output: o0, .. }) = st.for_seat(0) else {
        panic!("esperado Continue para seat 0");
    };
    let GameState::State(MoveOutcome::Continue { output: o1, .. }) = st.for_seat(1) else {
        panic!("esperado Continue para seat 1");
    };

    assert_eq!(o0, vec!["SEGREDO_0"]);
    assert_eq!(o1, vec!["SEGREDO_1"]);
}

#[tokio::test]
async fn outputs_respeita_shared_output_false_na_sala() {
    let room = room(HiddenMockGame::new());

    let st = room.snapshot().await;
    let GameState::State(MoveOutcome::Continue { output, .. }) = st.for_seat(1) else {
        panic!("esperado Continue");
    };
    assert_eq!(output, vec!["VISAO_SECRETA_P1"]);
}

#[tokio::test]
async fn chat_nao_reseta_inatividade_e_jogada_atualiza_relógio() {
    let r = room(HiddenMockGame::new());

    {
        let mut g = r.lock().await;
        g.seat_grace = Duration::from_millis(50);
        g.last_move[0] = Some(Instant::now() - Duration::from_millis(60));
    }

    let _ = r.chat(TOK_P1, "mensagem no chat").await.unwrap();
    let expired_before_play = r.check_seat_grace().await;
    assert!(expired_before_play.is_some(), "chat não deve resetar seat_grace");
}

#[tokio::test]
async fn seat_grace_expira_apenas_jogador_do_turno_e_limpa_fantasma() {
    let r = room(HiddenMockGame::new());

    let old_fig_p1 = {
        let mut g = r.lock().await;
        g.seat_grace = Duration::from_millis(10);
        g.turn = 0;
        g.last_move[0] = Some(Instant::now() - Duration::from_millis(20));
        g.last_move[1] = Some(Instant::now());
        g.agents[0].fig
    };

    let expired = r.check_seat_grace().await.expect("deve expirar o jogador do turno");
    assert_eq!(expired.seat, 0, "apenas assento 0 deve ser removido");
    assert_eq!(expired.name, "alice");

    {
        let g = r.lock().await;
        assert_eq!(g.agents[1].name, "bob");
        assert!(g.agents[1].token.is_some());
        assert!(g.agents[0].token.is_none());
        assert_eq!(g.agents[0].name, g.agents[0].default_name);
        assert_eq!(g.agents[0].fig, g.agents[0].default_fig);
    }

    let claimed = r.claim(Some("alice".to_string()), Some(old_fig_p1)).await.unwrap();
    assert_eq!(claimed.joined, "alice");
}

#[tokio::test]
async fn play_passa_turno_e_inicia_last_move_do_proximo_jogador() {
    let r = room(HiddenMockGame::new());

    {
        let mut g = r.lock().await;
        g.seat_grace = Duration::from_millis(25);
        g.last_move[0] = Some(Instant::now());
        g.last_move[1] = None;
    }

    let res = r.play(TOK_P1, "0", None).await.unwrap();
    assert!(matches!(
        res,
        PlayResult::Fresh(GameState::State(MoveOutcome::Continue { next_player, .. }))
            if next_player == "bob"
    ));

    assert!(r.check_seat_grace().await.is_none());

    tokio::time::sleep(Duration::from_millis(35)).await;

    let expired = r.check_seat_grace().await.expect("bob deve expirar após seat_grace");
    assert_eq!(expired.seat, 1);
    assert_eq!(expired.name, "bob");
}

#[tokio::test]
async fn rematch_pending_expira_quem_nao_votou_e_limpa_assento() {
    let r = room_opts(HiddenMockGame::new(), true);

    {
        let mut g = r.lock().await;
        g.rematch_timeout = Duration::from_millis(15);
    }

    let st = r.rematch(TOK_P1, true, None).await.unwrap();
    assert!(matches!(
        st,
        PlayResult::Fresh(GameState::State(MoveOutcome::RematchPending { ref who })) if who == "bob"
    ));

    assert!(r.check_rematch_timeout().await.is_none());

    tokio::time::sleep(Duration::from_millis(25)).await;

    let ExpiredRematch::Kicked { seat, name, state } = r.check_rematch_timeout().await
        .expect("deve expirar quem não votou na revanche")
    else {
        panic!("esperava Kicked, veio Collapsed");
    };

    assert_eq!(seat, 1);
    assert_eq!(name, "bob");
    assert!(matches!(
        state,
        GameState::State(MoveOutcome::RematchDeclined { ref by }) if by == "bob"
    ));

    let g = r.lock().await;
    assert!(g.agents[1].token.is_none());
    assert_eq!(g.agents[1].name, g.agents[1].default_name);
    assert_eq!(g.agents[1].fig, g.agents[1].default_fig);
    assert!(g.agents[0].token.is_some());
    assert!(g.rematch_since.is_none());
}

#[tokio::test]
async fn rematch_pending_evaporado_colapsa_sem_expulsar() {
    let r = room_opts(HiddenMockGame::new(), true);

    {
        let mut g = r.lock().await;
        g.rematch_timeout = Duration::from_millis(15);
    }

    let st = r.rematch(TOK_P1, true, None).await.unwrap();
    assert!(matches!(
        st,
        PlayResult::Fresh(GameState::State(MoveOutcome::RematchPending { ref who })) if who == "bob"
    ));

    r.quit(TOK_P2).await.unwrap();

    tokio::time::sleep(Duration::from_millis(25)).await;

    let expired = r.check_rematch_timeout().await
        .expect("timer deve resolver o pendente evaporado");

    let ExpiredRematch::Collapsed { state } = expired else {
        panic!("esperava Collapsed, veio Kicked");
    };
    assert!(matches!(state, GameState::State(MoveOutcome::Continue { .. })));

    let g = r.lock().await;
    assert!(g.agents[0].token.is_some());
}

#[tokio::test]
async fn rematch_aceito_por_todos_reseta_e_limpa_rematch_since() {
    let r = room_opts(HiddenMockGame::new(), true);

    let _ = r.rematch(TOK_P1, true, None).await.unwrap();
    assert!(r.lock().await.rematch_since.is_some());

    let res = r.rematch(TOK_P2, true, None).await.unwrap();
    assert!(matches!(
        res,
        PlayResult::Fresh(GameState::State(MoveOutcome::Continue { .. }))
    ));

    let g = r.lock().await;
    assert!(!g.finished);
    assert_eq!(g.round, 1);
    assert!(g.rematch_since.is_none());
}