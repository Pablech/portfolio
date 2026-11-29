use std::{num::NonZeroUsize, time::Duration};

use lru::LruCache;
use tokio::sync::Mutex;

use site::games::{
    Agent, GameError, GameLogic, GameRoom,
    registry::build_agents,
};

pub const TOK_P1: &str = "tok-p1";
pub const TOK_P2: &str = "tok-p2";

pub fn human_agents() -> Vec<Agent> {
    let mut agents = build_agents(Some("alice".to_string()), Some('X'), false, 2);

    agents[0].token = Some(TOK_P1.into());
    agents[1].name = "bob".into();
    agents[1].token = Some(TOK_P2.into());

    agents
}

pub fn room_opts<G: GameLogic>(game: G, finished: bool) -> Mutex<GameRoom<G>> {
    let seats = G::SEATS;
    Mutex::new(GameRoom {
        room_id: "testroom".into(),
        game,
        agents: human_agents(),
        turn: 0,
        finished, 
        brains: (0..seats).map(|_| None).collect(),
        request_cache: LruCache::new(NonZeroUsize::new(10).unwrap()),
        rematch_votes: vec![false; seats],
        rematch_since: None,
        rematch_timeout: Duration::from_secs(60),
        round: 0,
        last_chat: vec![None; seats],
        last_left: vec![None; seats],
        last_move: vec![None; seats],
        seat_grace: Duration::from_secs(3 * 60),
    })
}

pub fn room<G: GameLogic>(game: G) -> Mutex<GameRoom<G>> {
    room_opts(game, false)
}

pub struct HiddenMockGame {
    views: Vec<String>,
}

impl GameLogic for HiddenMockGame {
    const SEATS: usize = 2;

    fn new() -> Self {
        Self {
            views: vec!["VISAO_SECRETA_P0".into(), "VISAO_SECRETA_P1".into()],
        }
    }
    fn legal_moves(&self) -> Vec<usize> { vec![0] }
    fn place(&mut self, _col: usize, _player: u8) -> Result<(), GameError> { Ok(()) }
    fn check_win(&self, _player: u8) -> bool { false }
    fn check_draw(&self) -> bool { false }
    fn shared_output(&self) -> bool { false }
    fn output(&self, _agents: &[Agent], seat: &Option<usize>) -> String {
        match seat {
            Some(i) => self.views.get(*i).cloned().unwrap_or_default(),
            None => String::new(),
        }
    }
    fn move_label(_mv: usize) -> String { String::new() }
    fn parse_input(_input: &str) -> Result<usize, GameError> { Ok(0) }
    fn next_turn(&self, current_turn: usize, num_seats: usize) -> usize {
        (current_turn + 1) % num_seats
    }
}