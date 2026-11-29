use site::games::{connect4::Conn4Table, GameError, GameState, MoveOutcome, PlayResult, GameLogic, RoomHandle};

use crate::common::room::{room, TOK_P1, TOK_P2};

#[test]
fn empate_total_sem_vencedor() {
    let mut t = Conn4Table::new();
    let piece = |r: usize, c: usize| -> u8 { if (r + 2 * c) % 4 < 2 { 1 } else { 2 } };

    for c in 0..7 {
        for r in (0..6).rev() {
            t.place(c, piece(r, c)).unwrap();
        }
    }

    assert!(t.check_draw(), "board cheio deve ser empate");
    assert!(!t.check_win(1) && !t.check_win(2), "pattern não pode dar 4 em linha");
    assert!(t.legal_moves().is_empty());
}

#[test]
fn coluna_cheia_e_rejeitada() {
    let mut t = Conn4Table::new();
    for _ in 0..6 {
        assert!(t.place(0, 1).is_ok());
    }
    assert!(matches!(t.place(0, 1), Err(GameError::ErrorMove(_))));
    assert!(!t.legal_moves().contains(&0));
}

#[test]
fn is_win_with_detecta_vitoria_vertical_na_ultima_coluna() {
    let mut t = Conn4Table::new();
    for _ in 0..3 {
        t.place(6, 1).unwrap();
    }
    assert!(t.is_win_with(6, 1), "deveria detectar a quarta peça vencendo");
    assert!(!t.is_win_with(5, 1), "jogar noutra coluna não vence");
}

#[test]
fn vitoria_horizontal_e_empate_na_regra() {
    let mut t = Conn4Table::new();
    t.place(0, 1).unwrap(); t.place(0, 2).unwrap();
    t.place(1, 1).unwrap(); t.place(1, 2).unwrap();
    t.place(2, 1).unwrap(); t.place(2, 2).unwrap();
    assert!(t.is_win_with(3, 1));
    t.place(3, 1).unwrap();
    assert!(t.check_win(1));
}

#[tokio::test]
async fn parse_rejeita_input_fora_do_protocolo() {
    let room = room(Conn4Table::new());

    let err = room.play(TOK_P1, "banana", None).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorMove(_)));

    let err = room.play(TOK_P1, "99", None).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorMove(_)));
}

#[tokio::test]
async fn vitoria_via_protocolo_e_empate_de_jogo() {
    let room = room(Conn4Table::new());
    let seq = [
        (TOK_P1, "7", "bob"), (TOK_P2, "5", "alice"),
        (TOK_P1, "7", "bob"), (TOK_P2, "5", "alice"),
        (TOK_P1, "7", "bob"), (TOK_P2, "5", "alice"),
        (TOK_P1, "7", "WIN"),
    ];
    for (token, input, expect) in seq {
        let st = room.play(token, input, None).await.unwrap();
        match st {
            PlayResult::Fresh(GameState::State(MoveOutcome::Win { winner, .. })) =>
                assert_eq!(winner, "alice"),
            PlayResult::Fresh(GameState::State(MoveOutcome::Continue { next_player, .. })) =>
                assert_eq!(next_player, expect),
            other => panic!("inesperado: {:?}", other),
        }
    }

    let err = room.play(TOK_P1, "4", None).await.unwrap_err();
    assert!(matches!(err, GameError::ErrorMove(ref m) if m.contains("encerrada")));
}

#[tokio::test]
async fn vitoria_vertical_ponta_a_ponta_na_coluna_7() {
    let room = room(Conn4Table::new());
    let seq = [
        (TOK_P1, "6", "bob"),
        (TOK_P2, "5", "alice"),
        (TOK_P1, "6", "bob"),
        (TOK_P2, "5", "alice"),
        (TOK_P1, "6", "bob"),
        (TOK_P2, "5", "alice"),
        (TOK_P1, "6", "WIN"),
    ];

    for (token, input, expect) in seq {
        let st = room.play(token, input, None).await.unwrap();
        match st {
            PlayResult::Fresh(GameState::State(MoveOutcome::Win { winner, .. })) =>
                assert_eq!(winner, "alice"),
            PlayResult::Fresh(GameState::State(MoveOutcome::Continue { next_player, .. })) =>
                assert_eq!(next_player, expect),
            other => panic!("estado inesperado: {:?}", other),
        }
    }
}