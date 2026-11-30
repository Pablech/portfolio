//! The wire protocol: every Serde type crossing the WebSocket.
//!
//! Serialization conventions used throughout:
//!
//! - Inbound messages are tagged enums (`tag = "action", content =
//!   "data"`): clients send `{"action": "play", "data": {...}}`.
//! - Outbound state is tagged by `status`; game states ride inside as
//!   an untagged enum resolved by shape.
//! - `MoveOutcome`, `GameError`, `GameState` use snake_case variant
//!   names on the wire.
//!
//! Idempotency contract: most actions carry an optional `req_id`. The
//! room caches the last [`GameState`] per `req_id` and replays it for
//! duplicated requests, so a retried client action is safe and free —
//! `PlayResult::Fresh` vs `Replayed` distinguishes the two outcomes.
//!
//! Rematch protocol (state machine shared by both games): after a win
//! or draw the game emits [`MoveOutcome::RematchPending`]; each seat
//! votes via [`ClientMsg::Rematch`]. All-in resets to a fresh board,
//! [`MoveOutcome::RematchDeclined`] ejects whoever refused, and a
//! timeout expels the non-voters (see [`crate::games::ExpiredRematch`]).

use serde::{Deserialize, Serialize};

/// Result of an accepted, validated move.
///
/// `output` is pre-rendered board text (backend-drawn, ready to print).
/// The `next_player`/`winner` names are display names of seated agents.
/// Result of an accepted, validated move.
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "snake_case")]
pub enum MoveOutcome {
    /// Move applied; game continues.
    Continue {
        /// Backend-drawn board text, ready to print.
        output: Vec<String>,
        /// Display name of the seat that moves next.
        next_player: String,
    },
    /// Move applied; game over with a winner.
    Win {
        /// Backend-drawn board text, ready to print.
        output: Vec<String>,
        /// Display name of the winning seat.
        winner: String,
    },
    /// Move applied; board full with no winner.
    Draw {
        /// Backend-drawn board text, ready to print.
        output: Vec<String>,
    },
    /// Game ended; rematch voting opened, announced to this player.
    RematchPending {
        /// Name of a human seat that has not voted yet.
        who: String,
    },
    /// At least one player declined; the decliner is ejected.
    RematchDeclined {
        /// Display name of the seat that refused.
        by: String,
    },
}

/// Domain error vocabulary, shared by WS responses and HTTP `ApiError`.
///
/// Every variant carries a user-facing message (PT-BR terminal text) —
/// they are rendered verbatim, never matched on by the frontend.
/// HTTP status codes derive from the `as_tuple` mapping on the games
/// side, not from these variant names.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub enum GameError {
    /// Move rejected by the rules (illegal move, not your turn).
    ErrorMove(String),
    /// Join/seat operation rejected (room full, identity conflict).
    ErrorJoin(String),
    /// Input failed structural validation (unparseable command).
    ErrorValidation(String),
    /// Referenced room/seat/token does not exist.
    ErrorNotFound(String),
    /// Protocol misuse (unknown game id, malformed action).
    ErrorProtocol(String),
}

/// Snapshot-or-event value pushed through the WS channel.
///
/// Untagged on the wire: resolved by JSON shape. `JoinInfo` confirms a
/// WS session attach (including whether chat is active — chat exists
/// only in rooms with 2+ humans). `State` wraps the current outcome,
/// `Error` mirrors [`GameError`] without HTTP framing.
#[derive(Debug, Serialize, Clone)]
#[serde(untagged)]
pub enum GameState {
    /// Confirmation of a connected seat.
    /// Confirmation of a connected seat.
    JoinInfo {
        /// Display name assigned to the joined seat.
        joined: String,
        /// Room identifier.
        room_id: String,
        /// Whether chat is active in this room (2+ humans).
        chat: bool,
        /// Seat index of the confirmed session.
        seat: usize,
    },
    /// The current game outcome/state.
    State(MoveOutcome),
    /// Domain error as a state, not a transport failure.
    Error(GameError),
}

/// Inbound WS commands, one per client action.
///
/// Every action authenticates by seat `token`; none is accepted
/// anonymously. `Join` attaches an authenticated seat to the live
/// session, `Play` submits a move, `Rematch` casts a rematch vote,
/// `Chat` publishes a chat line (only valid when chat is active),
/// `Quit` detaches explicitly — releasing the seat immediately,
/// unlike an accidental disconnect which honors seat grace.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", content = "data", rename_all = "lowercase")]
pub enum ClientMsg {
        /// Authenticate and attach to the room as the token's seat.
    Join {
        /// Seat token authenticating the action.
        token: String,
        /// Client idempotency key; duplicates replay the cached answer.
        req_id: Option<String>,
    },
    /// Submit a move parsed by the game's input grammar.
    Play {
        /// Seat token authenticating the action.
        token: String,
        /// Raw command text submitted by the player.
        input: String,
        /// Client idempotency key; duplicates replay the cached answer.
        req_id: Option<String>,
    },
    /// Cast a rematch vote.
    Rematch {
        /// Seat token authenticating the action.
        token: String,
        /// `true` votes for a rematch; `false` declines it.
        accept: bool,
        /// Client idempotency key; duplicates replay the cached answer.
        req_id: Option<String>,
    },
    /// Publish a chat message (only valid when chat is active).
    Chat {
        /// Seat token authenticating the action.
        token: String,
        /// Chat message body.
        text: String,
    },
    /// Leave deliberately; frees the seat at once.
    Quit {
        /// Seat token authenticating the action.
        token: String,
        /// Client idempotency key; duplicates replay the cached answer.
        req_id: Option<String>,
    },
}

/// Outbound WS messages, the server's half of the protocol.
///
/// `Error` carries an HTTP-style `code` so the frontend can render
/// failures uniformly; `State` echoes the triggering `req_id` when one
/// was supplied, closing the idempotency loop.
#[derive(Debug, Serialize, Clone)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ServerMsg {
    /// Seat attached: resolved identity and chat availability.
    Joined {
        /// Resolved display name.
        name: String,
        /// Room identifier.
        room_id: String,
        /// Whether chat is active (2+ humans).
        chat: bool,
    },
    /// Action rejected, with the HTTP-equivalent status code.
    Error {
        /// HTTP-style status code (see [`crate::games::GameError::code`]).
        code: u16,
        /// User-facing message, rendered verbatim.
        message: String,
    },
    /// New game state, tagged with the originating `req_id` when present.
    State {
        /// The projected game state for the receiving seat.
        state: GameState,
        /// Echo of the request's idempotency key, closing the loop.
        req_id: Option<String>,
    },
    /// Chat line from a seated player.
    Chat {
        /// Author's display name.
        author: String,
        /// Message body, trimmed server-side.
        text: String,
    },
    /// Seat released (quit, disconnect or ejection).
    Left {
        /// Display name of the departed seat.
        name: String,
    },
    /// Explicit quit acknowledgment.
    Quit {
        /// Display name of the quitting seat.
        name: String,
    },
}

/// Whether an agent at a seat is controlled by a person or the CPU.
#[derive(Debug, Clone)]
pub enum AgentKind {
    /// Driven by a human over the WebSocket.
    Human,
    /// Driven by a boxed [`crate::games::domain::traits::CpuBrain`].
    Cpu,
}

/// Outcome of a room operation, distinguishing computation from replay.
///
/// [`PlayResult::Replayed`] means the same `req_id` was seen before and
/// the cached state was returned — no rule was evaluated twice, so
/// retries can never double-move.
#[derive(Debug)]
pub enum PlayResult {
    /// First evaluation of this action.
    Fresh(GameState),
    /// Cached answer for a previously seen `req_id`.
    Replayed(GameState),
}

/// Catalogue of playable games.
///
/// The enum itself is dumb data: wire parsing ([`std::str::FromStr`]) and room
/// construction ([`GameKind::create`]) live in
/// [`crate::games::registry`], keeping this type generic-free.
pub enum GameKind {
    /// Connect Four, 1×2 seats.
    Connect4,
    /// Battleship, 1×2 seats.
    BattleShips,
}