use crate::{games::{ExpiredRematch, ExpiredSeat, domain::{
    enums::{GameError, GameState, PlayResult}, 
    structs::Agent
}}, handlers::structs::ClaimedSeat};

pub trait GameLogic: Send + Sync + 'static {
    const SEATS: usize;
    fn new() -> Self where Self: Sized;
    fn legal_moves(&self) -> Vec<usize>;
    fn output(&self, players: &[Agent], seat: &Option<usize>) -> String;
    fn place(&mut self, mv: usize, player: u8) -> Result<(), GameError>;
    fn check_win(&self, fig: u8) -> bool;
    fn check_draw(&self) -> bool;
    fn shared_output(&self) -> bool;
    fn parse_input(input: &str) -> Result<usize, GameError>;
    fn move_label(mv: usize) -> String;
    fn on_host_seated(&mut self) {}
    fn on_table_full(&mut self) {}
    fn next_turn(&self, current_turn: usize, num_seats: usize) -> usize;
}

pub trait CpuBrain<L: GameLogic>: Send + Sync + 'static {
    fn choose(&self, table: &L, legal: &[usize], me: u8) -> usize;
}

#[async_trait::async_trait]
pub trait RoomHandle: Send + Sync {
    async fn join(&self, token: &str, req_id: Option<&str>) -> Result<GameState, GameError>;
    async fn play(&self, token: &str, input: &str, req_id: Option<&str>) -> Result<PlayResult, GameError>;
    async fn rematch(&self, token: &str, accept: bool, req_id: Option<&str>) -> Result<PlayResult, GameError>;
    async fn claim(&self, name: Option<String>, fig: Option<char>) -> Result<ClaimedSeat, GameError>;
    async fn snapshot(&self) -> GameState;
    async fn rematch_cycle(&self) -> u64;
    async fn timeout_rematch(&self, cycle: u64) -> Option<(usize, String, String, GameState)>;
    async fn chat(&self, token: &str, text: &str) -> Result<String, GameError>;
    async fn leave(&self, token: &str) -> Result<String, GameError>;
    async fn quit(&self, token: &str) -> Result<String, GameError>;
    async fn check_seat_grace(&self) -> Option<ExpiredSeat>;
    async fn check_rematch_timeout(&self) -> Option<ExpiredRematch>;
}