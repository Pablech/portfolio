//! The abstraction seams of the games backend.
//!
//! Three traits, three different jobs:
//!
//! - [`GameLogic`] — the *rules* of a game, implemented by a table type
//!   (pure rules, no I/O, no concurrency). Rooms own one table; the room
//!   orchestrates turns, the table validates and renders.
//! - [`CpuBrain<L>`] — the *strategy* of a CPU seat over some `GameLogic`.
//!   Pure decision function: table in, move out.
//! - [`RoomHandle`] — the *lifecycle* interface a live room exposes to
//!   the hub and WS layer. Async and type-erased (`dyn`), because the
//!   hub stores heterogeneous games.
//!
//! Input grammar note: [`GameLogic::parse_input`] is an associated
//! function (no `&self`) so input validation is callable without a live
//! table instance — useful for pre-validating before locking a room.

use crate::{games::{ExpiredRematch, ExpiredSeat, domain::{
    enums::{GameError, GameState, PlayResult},
    structs::Agent
}}, handlers::structs::ClaimedSeat};

/// Rules of one game, expressed against seats and figures.
///
/// Table types own the board only — never the seat roster, tokens or
/// turn pointer. [`Self::place`] mutates; everything else reads.
/// Rendering ([`Self::output`]) produces the exact text the terminal
/// prints: the backend draws the board, the frontend never parses it.
pub trait GameLogic: Send + Sync + 'static {
    /// Fixed seat count of this game (compile-time, drives room sizing).
    const SEATS: usize;

    /// Fresh board for a new room or a reset round.
    fn new() -> Self where Self: Sized;

    /// Indices of moves currently accepted by [`Self::place`].
    fn legal_moves(&self) -> Vec<usize>;

    /// Renders the board from one seat's perspective.
    ///
    /// `seat = None` is the omniscient/spectator view. Seat-private
    /// information (e.g. a player's own ships) is shown only in that
    /// seat's rendering — this is where per-seat visibility lives.
    fn output(&self, players: &[Agent], seat: &Option<usize>) -> String;

    /// Applies a validated, legal move for `player` (1-based figure id).
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] on illegal/out-of-range moves. Callers
    /// must have checked [`Self::legal_moves`] first for the friendly
    /// message path; this is the enforcement backstop.
    fn place(&mut self, mv: usize, player: u8) -> Result<(), GameError>;

    /// Whether `fig`'s owner satisfies this game's victory condition.
    fn check_win(&self, fig: u8) -> bool;

    /// Whether the board is exhausted with no winner.
    fn check_draw(&self) -> bool;

    /// Whether every seat sees the same rendering (shared-output games).
    ///
    /// `true` (Connect 4): one board broadcast. `false` (Battleship):
    /// per-seat unicast rendering via [`Self::output`].
    fn shared_output(&self) -> bool;

    /// Parses a raw command string into a move index.
    ///
    /// Shared grammar between both games today (column/coordinate
    /// numbers); invalid input yields [`GameError::ErrorValidation`].
    fn parse_input(input: &str) -> Result<usize, GameError>;

    /// Human-readable label of a move index for output rendering.
    fn move_label(mv: usize) -> String;

    /// Hook: fired once after the host takes seat 0.
    ///
    /// Default: nothing. Lets a game seed board asymmetries that depend
    /// on the host (e.g. Battleship board generation ordering).
    fn on_host_seated(&mut self) {}

    /// Hook: fired once when every seat of the room is occupied.
    fn on_table_full(&mut self) {}

    /// Whose turn follows `current_turn`.
    ///
    /// Default rotation policy lives here rather than in the room so a
    /// game could implement skips/bounce if ever needed.
    fn next_turn(&self, current_turn: usize, num_seats: usize) -> usize;
}

/// Decision policy of one CPU seat over a game's rules.
///
/// Contract: returns an element of `legal` (panicking outside it is a
/// brain bug, not a room bug). `me` is the 1-based figure id the brain
/// plays as. Implementations must be cheap, side-effect free and
/// callable concurrently (immutably borrowed table).
pub trait CpuBrain<L: GameLogic>: Send + Sync + 'static {
    /// Chooses the next move among the currently legal ones.
    fn choose(&self, table: &L, legal: &[usize], me: u8) -> usize;
}

/// Lifecycle interface of a live room, driven by hub and WS layer.
///
/// This is the type-erased seam: WS code holds
/// `Arc<dyn RoomHandle>` without knowing the game. Method-level
/// contracts (token semantics, seat grace, rematch ejection) are
/// enforced by the generic `GameRoom` implementation shared by all
/// games — games never reimplement this trait.
///
/// # Errors
///
/// Every fallible method maps domain failures to
/// [`GameError`]; the WS layer converts them to [`crate::games::ServerMsg::Error`].
#[async_trait::async_trait]
pub trait RoomHandle: Send + Sync {
    /// Attaches the token's seat to this live session, replaying state
    /// when `req_id` was seen before.
    async fn join(&self, token: &str, req_id: Option<&str>) -> Result<GameState, GameError>;

    /// Validates and applies a move for the token's seat.
    async fn play(&self, token: &str, input: &str, req_id: Option<&str>) -> Result<PlayResult, GameError>;

    /// Casts a rematch vote; resolves the vote when it completes.
    async fn rematch(&self, token: &str, accept: bool, req_id: Option<&str>) -> Result<PlayResult, GameError>;

    /// Claims a vacant seat with the requested (or defaulted) identity,
    /// minting a fresh seat token.
    async fn claim(&self, name: Option<String>, fig: Option<char>) -> Result<ClaimedSeat, GameError>;

    /// Current rendering-agnostic state snapshot (no auth required).
    async fn snapshot(&self) -> GameState;

    /// Publishes a chat line under the token's identity.
    async fn chat(&self, token: &str, text: &str) -> Result<String, GameError>;

    /// Leaves the seat without terminating the session forcibly
    /// (disconnect reconciliation path).
    async fn leave(&self, token: &str) -> Result<String, GameError>;

    /// Explicit quit: releases the seat immediately, bypassing grace.
    async fn quit(&self, token: &str) -> Result<String, GameError>;

    /// Seat-grace sweep: reports at most one expired seat per call.
    async fn check_seat_grace(&self) -> Option<ExpiredSeat>;

    /// Rematch sweep: reports expiry of the voting window, if any.
    async fn check_rematch_timeout(&self) -> Option<ExpiredRematch>;
}