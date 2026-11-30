//! Shared state carriers of the games backend.
//!
//! Layering: [`Agent`] is a seated player (identity + auth), [`GameRoom`]
//! is one game's full mutable state (generic over its [`GameLogic`] and
//! indexed by seat everywhere), and [`GameHub`] is the root of ownership:
//! it keeps every live room behind an [`Arc`] + [`crate::games::domain::traits::RoomHandle`]
//! so WS sessions talk to rooms through type-erased handles while the
//! hub watches their lifecycle.
//!
//! Seat-indexed vectors (`turn`, `rematch_votes`, `last_*`, and the
//! brain column) are **always sized to the seat count**; nothing indexes
//! beyond `GameLogic::SEATS`. Timing fields measure wall-clock via
//! [`Instant`] and all durations come from `EnvSetting`.

use std::{sync::{Arc, atomic::{AtomicBool, AtomicUsize}}, time::{Duration, Instant}};
use dashmap::DashMap;
use lru::LruCache;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc};
use axum::http::StatusCode;

use crate::games::{ServerMsg, domain::{
    enums::{AgentKind, GameState}, traits::{CpuBrain, GameLogic, RoomHandle},
}};

/// Minimal identity slice handed to CPU brains when choosing moves.
///
/// Brains see only what fairness requires: their own identity plus the
/// figure mapping of every seat — deliberately no board internals, those
/// go through the typed table.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Cpu {
    /// CPU display name as seen on the board.
    pub name: String,
    /// CPU board figure.
    pub fig: char,
    /// Figures of every seat, indexed by seat number.
    pub players_fig: Vec<char>,
}

/// A human player's identity-only view (no token, no seat).
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Human {
    /// Display name.
    pub name: String,
    /// Board figure.
    pub fig: char,
}

/// The shipped CPU brain — one `CpuBrain` impl per game, tuned per rules:
/// Connect 4 plays win-now/block-then-random; Battleship uses density
/// targeting with hit pursuit. Stateless; all behaviour lives in the
/// per-game `CpuBrain` impls.
#[derive(Debug, Default)]
pub struct SmartishBrain;

/// One seated player: identity, figure and optional authentication.
///
/// Invariants: `token` is `Some` exactly for seats that may drive the
/// game over WS — hosts from creation, joiners from `claim`, and *never*
/// CPUs. `default_*` records what the seat fell back to when its request
/// was defaulted, so a vacated-and-reclaimed seat can be rebuilt.
pub struct Agent {
    /// Human or CPU driver.
    pub kind: AgentKind,
    /// Display name (collision-resolved, may carry a seat suffix).
    pub name: String,
    /// Board figure, unique within the room.
    pub fig: char,
    /// Seat token; `None` for unauthenticated seats (CPUs, open PvP seats).
    pub token: Option<String>,
    /// Fallback name this seat would adopt if recreated.
    pub default_name: String,
    /// Fallback figure this seat would adopt if recreated.
    pub default_fig: char,
}

/// Result of a successful room creation, returned to the HTTP caller.
pub struct CreatedRoom {
    /// Public room identifier to join/WS-connect against.
    pub room_id: String,
    /// Host's seat token (seat 0).
    pub host_token: String,
}

/// Ownership root of all live rooms and their lifecycle timers.
///
/// Durations (all sourced from env) drive the watchdog tasks:
/// `reap_grace` for treating an accidental disconnect as final,
/// `orphan_ttl` for ownerless rooms, `seat_grace` for how long a
/// disconnected seat stays reserved, `rematch_timeout` for rematch
/// voting. Rooms live in a [`DashMap`] keyed by `room_id`, each held as
/// `Arc<LiveRoom>` so concurrent WS sessions can hold references safely.
pub struct GameHub {
    /// Live rooms by public id.
    pub rooms: DashMap<String, Arc<LiveRoom>>,
    /// Values arrive in minutes and are converted in [GameHub::new]
    /// Disconnect that outlives this is treated as a final leave.
    pub reap_grace: Duration,
    /// Ownerless rooms younger than this survive; older are reaped.
    pub orphan_ttl: Duration,
    /// Seat reservation window for accidental disconnects.
    pub seat_grace: Duration,
    /// Rematch voting window before non-voters are ejected.
    pub rematch_timeout: Duration,
}

/// Full mutable state of one running game, generic over its rules.
///
/// Every per-seat `Vec` is parallel-indexed by seat number. The room is
/// the single source of truth for turn state (`turn`, `finished`,
/// `round`); table types must not keep their own notion of whose turn
/// it is.
///
/// `request_cache` implements the idempotency contract: recent
/// `req_id`s map to the [`GameState`] answered at the time. It is
/// size-bounded (LRU) so retry storms cannot grow it unbounded.
pub struct GameRoom<L: GameLogic> {
    /// Public identifier, immutable after creation.
    pub room_id: String,
    /// Rule state (board, ships, marks...).
    pub game: L,
    /// Seat roster, ordered by seat number.
    pub agents: Vec<Agent>,
    /// Seat index whose turn it is.
    pub turn: usize,
    /// `true` after a win/draw until a reset (rematch or fresh join).
    pub finished: bool,
    /// CPU strategy per seat (`None` for humans/empty seats).
    pub brains: Vec<Option<Box<dyn CpuBrain<L>>>>,
    /// LRU of recent `req_id` → answered state for idempotent retries.
    pub request_cache: LruCache<String, GameState>,
    /// One rematch vote per seat (meaningful only while voting is open).
    pub rematch_votes: Vec<bool>,
    /// When the current rematch voting window opened, if open.
    pub rematch_since: Option<Instant>,
    /// Voting window length, copied from the hub at creation.
    pub rematch_timeout: Duration,
    /// Completed match count in this room (increments on reset).
    pub round: usize,
    /// Last chat emission per seat — backs the chat rate limit.
    pub last_chat: Vec<Option<Instant>>,
    /// When each seat last left/was disconnected — backs seat grace.
    pub last_left: Vec<Option<Instant>>,
    /// Last accepted move per seat — backs idle-seat detection.
    pub last_move: Vec<Option<Instant>>,
    /// Seat reservation window, copied from the hub at creation.
    pub seat_grace: Duration,
}

/// The type-erased view of a live room shared with WS sessions.
///
/// Exists so the hub can store heterogeneous games
/// (`GameRoom<Conn4Table>`, `GameRoom<BattleShipTable>`) under one map
/// value while WS code drives them through the
/// [`RoomHandle`] vtable, unaware of the concrete table type.
///
/// Delivery topology: `tx` is the room-wide broadcast bus (residual
/// announcements), `seats` holds per-seat unicast pipes so seat-private
/// output (e.g. hidden ship boards) never leaks across seats. `teams`
/// seats-to-team mapping, prepared for future team modes.
pub struct LiveRoom {
    /// Type-erased room handle driving all lifecycle operations.
    pub handle: Arc<dyn RoomHandle>,
    /// Broadcast fan-out for room-wide announcements.
    pub tx: broadcast::Sender<ServerMsg>,
    /// Per-seat unicast senders, present only for attached sessions.
    pub seats: DashMap<usize, mpsc::Sender<String>>,
    /// Seat → team id (reserved for team modes).
    pub teams: DashMap<usize, usize>,
    /// Number of currently attached sessions.
    pub live: AtomicUsize,
    /// Whether anyone ever joined — rooms that never saw a player age
    /// out under `orphan_ttl`.
    pub ever_joined: AtomicBool,
}

/// A transport-level WS failure (HTTP-style code + user message).
///
/// Distinct from [`crate::games::domain::enums::GameError`]: this
/// reports *connection/session* problems (bad upgrade, unknown route),
/// while `GameError` reports game-domain problems.
pub struct WsError(pub StatusCode, pub String);

/// Report of a seat whose grace window expired.
///
/// Emitted by the seat-grace watchdog; carrying the current
/// [`GameState`] lets the hub notify remaining players with the board
/// as it stands.
pub struct ExpiredSeat {
    /// Seat that timed out.
    pub seat: usize,
    /// Its display name at expiry.
    pub name: String,
    /// State the room was left in.
    pub state: GameState,
}

/// Report of a rematch voting window that expired.
#[derive(Debug)]
pub enum ExpiredRematch {
    /// Voting failed: the listed seat is ejected and cleaned up so the
    /// room can refill.
    Kicked {
        /// Seat index that failed to vote in time.
        seat: usize,
        /// Its display name at ejection.
        name: String,
        /// State the room was left in.
        state: GameState,
    },
    /// Nobody was around to vote: voting collapsed silently.
    Collapsed {
        /// State the room was left in.
        state: GameState,
    },
}