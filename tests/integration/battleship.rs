use site::games::{
    battleship::{
        area_clear, ship_cells,
        AgentSea, BattleShipTable, CELLS, FLEET, GRID,
    },
    CpuBrain, GameError, GameLogic, GameState, MoveOutcome, PlayResult, SmartishBrain, RoomHandle,
};

use crate::common::room::{human_agents, room, TOK_P1, TOK_P2};

fn sub(cells: [usize; 2]) -> AgentSea {
    let mut s = AgentSea::default();
    for (i, &(_, size, _)) in FLEET.iter().enumerate() {
        if i != 5 { s.hits[i] = size; }
    }
    s.ships[cells[0]] = 6;
    s.ships[cells[1]] = 6;
    s
}

#[test]
fn parse_aceita_coordenada_em_qualquer_casing() {
    assert_eq!(BattleShipTable::parse_input("B3").unwrap(), 13);
    assert_eq!(BattleShipTable::parse_input(" b3 ").unwrap(), 13, "trim + maiúsculas");
    assert_eq!(BattleShipTable::parse_input("a0").unwrap(), 0);
    assert_eq!(BattleShipTable::parse_input("J9").unwrap(), 99, "última célula válida");
}

#[test]
fn parse_rejeita_formatos_invalidos() {
    for bad in ["banana", "A", "A10", "K1", "A-", "1A", ""] {
        assert!(
            BattleShipTable::parse_input(bad).is_err(),
            "{bad:?} deveria ser rejeitado"
        );
    }
}

#[test]
fn move_label_formata_coordenada_inversa_do_parse() {
    assert_eq!(BattleShipTable::move_label(13), "B3");
    assert_eq!(BattleShipTable::move_label(0), "A0");
    assert_eq!(BattleShipTable::move_label(99), "J9");
    // ida e volta: parse(move_label(x)) == x
    for c in [0usize, 13, 55, 99] {
        let label = BattleShipTable::move_label(c);
        assert_eq!(BattleShipTable::parse_input(&label).unwrap(), c);
    }
}

#[test]
fn sea_random_respeita_frota_e_nao_cola_navios() {
    let sea = AgentSea::random(&mut rand::thread_rng());

    let ocupadas = sea.ships.iter().filter(|&&id| id != 0).count();
    assert_eq!(ocupadas, 19, "5+4+3+3+2+2 células ocupadas");

    for &(id, size, _) in &FLEET {
        assert_eq!(
            sea.ships.iter().filter(|&&s| s == id).count(),
            size as usize,
            "navio {id} deve ocupar exatamente {size} células"
        );
    }

    for c in 0..CELLS {
        let id = sea.ships[c];
        if id == 0 {
            continue;
        }
        let (row, col) = (c / GRID, c % GRID);
        for dr in -1i32..=1 {
            for dc in -1i32..=1 {
                let (nr, nc) = (row as i32 + dr, col as i32 + dc);
                if !(0..GRID as i32).contains(&nr) || !(0..GRID as i32).contains(&nc) {
                    continue;
                }
                let n = nr as usize * GRID + nc as usize;
                assert!(
                    sea.ships[n] == 0 || sea.ships[n] == id,
                    "navio {id} colado no navio {} na célula {n}",
                    sea.ships[n]
                );
            }
        }
    }
}

#[test]
fn deal_host_guest_deixa_partida_pronta_e_frotas_distintas() {
    let mut t = BattleShipTable::default();
    assert!(!t.started(), "sem deal nenhum, partida não começou");

    t.deal_host(&mut rand::thread_rng());
    assert!(!t.started(), "só o host: ainda falta o guest");

    t.deal_guest(&mut rand::thread_rng());
    assert!(t.started(), "dois mares sorteados: partida começou");
    assert_ne!(
        t.tables[0].ships, t.tables[1].ships,
        "tabuleiro do guest nunca pode igualar o do host (loop do deal_guest garante)"
    );
}

#[tokio::test]
async fn tiro_antes_do_deal_completo_e_rejeitado() {
    let mut t = BattleShipTable::default();
    t.deal_host(&mut rand::thread_rng());
    let room = room(t);

    let err = room.play(TOK_P1, "A0", None).await.unwrap_err();
    assert!(
        matches!(err, GameError::ErrorMove(ref m) if m.contains("não começou")),
        "só um mar na mesa: {:?}",
        err
    );
}

#[tokio::test]
async fn partida_ponta_a_ponta_acerto_extra_agua_e_vitoria() {
    let host = sub([98, 99]);
    let guest = sub([0, 1]);
    let room = room(BattleShipTable { tables: [host, guest] });

    let next = match room.play(TOK_P1, "A0", None).await.unwrap() {
        PlayResult::Fresh(GameState::State(
            MoveOutcome::Continue { next_player, .. },
        )) => next_player,
        other => panic!("A0 é acerto no sub do bob, esperado Continue: {:?}", other),
    };
    assert_eq!(next, "alice", "acerto mantém o turno");

    let err = room.play(TOK_P1, "A0", None).await.unwrap_err();
    assert!(
        matches!(err, GameError::ErrorMove(ref m) if m.contains("já atirou")),
        "tiro repetido: {:?}",
        err
    );

    let next = match room.play(TOK_P1, "C3", None).await.unwrap() {
        PlayResult::Fresh(GameState::State(
            MoveOutcome::Continue { next_player, .. },
        )) => next_player,
        other => panic!("C3 é água, esperado Continue: {:?}", other),
    };
    assert_eq!(next, "bob", "água passa o turno");

    let next = match room.play(TOK_P2, "J9", None).await.unwrap() {
        PlayResult::Fresh(GameState::State(
            MoveOutcome::Continue { next_player, .. },
        )) => next_player,
        other => panic!("J9 é acerto no sub da alice, esperado Continue: {:?}", other),
    };
    assert_eq!(next, "bob", "acerto mantém o turno");

    match room.play(TOK_P2, "J8", None).await.unwrap() {
        PlayResult::Fresh(GameState::State(MoveOutcome::Win { winner, .. })) => {
            assert_eq!(winner, "bob");
        }
        other => panic!("sub do host afundou, esperado Win: {:?}", other),
    }
}

// ---------------------------------------------------------------- render por assento

#[test]
fn render_marca_afundado_ultimo_tiro_e_visoes_isoladas() {
    let mut host = sub([98, 99]);
    host.last_move = Some(1);

    let mut guest = sub([0, 1]);
    guest.shots[0] = Some(true);
    guest.shots[1] = Some(true);
    guest.hits[5] = 2;

    let t = BattleShipTable { tables: [host, guest] };
    let agents = human_agents();

    let alice = t.output(&agents, &Some(0));
    assert!(alice.contains("Seu último tiro: A1 (acertou)"), "{alice}");
    assert!(alice.contains('†'), "mar do inimigo mostra afundado: {alice}");
    assert!(alice.contains("Frota — você: 1, inimigo: 0"), "{alice}");

    let bob = t.output(&agents, &Some(1));
    assert!(bob.contains('X'), "mar do bob mostra onde foi atingido: {bob}");
    assert!(bob.contains("Frota — você: 0, inimigo: 1"), "{bob}");

    assert_ne!(alice, bob, "shared_output=false: visões por assento são distintas");
}

#[test]
fn cpu_persegue_hit_pendente_no_ortogonal() {
    let mut foe = AgentSea::default();
    foe.ships[11] = 6;
    foe.ships[12] = 6;
    foe.shots[11] = Some(true);
    foe.hits[5] = 1;

    let table = BattleShipTable { tables: [AgentSea::default(), foe] };
    let legal = table.legal_moves();

    for _ in 0..20 {
        let mv = SmartishBrain.choose(&table, &legal, 1);
        assert!(
            [1, 10, 12, 21].contains(&mv),
            "com pendente em B1, CPU deve atirar em vizinho ortogonal, veio {mv}"
        );
    }
}

#[test]
fn cpu_nunca_repete_tiro_nem_reusa_req_de_submerso() {
    let mut foe = AgentSea::default();
    foe.ships[5] = 6;
    foe.ships[6] = 6;
    foe.shots[5] = Some(true);
    foe.shots[6] = Some(true);
    foe.shots[40] = Some(false);
    foe.hits[5] = 2; 

    let table = BattleShipTable { tables: [AgentSea::default(), foe] };
    let legal = table.legal_moves();

    for i in 0..50 {
        let mv = SmartishBrain.choose(&table, &legal, 1);
        assert!(
            foe.shots[mv].is_none(),
            "iteração {i}: CPU repetiu tiro na célula {mv}"
        );
    }
}

#[test]
fn ship_cells_horizontal_e_vertical() {
    assert_eq!(ship_cells(23, 3, false), vec![23, 24, 25]);
    assert_eq!(ship_cells(4, 3, true), vec![4, 14, 24]);
}

#[test]
fn area_clear_bloqueia_overlap_e_adjacencia() {
    let mut sea = AgentSea::default();
    sea.ships[45] = 1; // navio em E5

    assert!(!area_clear(&sea, &[45]), "overlap direto");
    assert!(!area_clear(&sea, &[44]), "diagonal colada");
    assert!(!area_clear(&sea, &[46]), "lado a lado");
    assert!(!area_clear(&sea, &[35]), "em cima, colada");
    assert!(area_clear(&sea, &[67]), "célula livre longe da frota");

    let cells = ship_cells(10, 2, false);
    assert!(area_clear(&sea, &cells));
}
