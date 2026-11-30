//! Real-time multiplayer games backend.
//!
//! Everything under this module shares one architecture:
//!
//! - [`GameHub`] (`gamehub`) owns the live rooms and their lifecycle
//!   watchdogs (orphan TTL, seat grace, rematch timeout).
//! - Each room holds seat `Agent`s and, when CPU opponents are present,
//!   boxed [`CpuBrain`] implementations (currently the heuristic
//!   [`SmartishBrain`] for both games).
//! - Game rules live in isolated table types ([`crate::games::connect4::Conn4Table`],
//!   [`crate::games::battleship::BattleShipTable`]) implementing [`GameLogic`]; the hub is
//!   deliberately game-agnostic — adding a game means a new table type,
//!   a `GameKind` arm and a `FromStr` entry, nothing else.
//! - Communication is WebSocket-first: HTTP (`create`/`join`) only mints
//!   seat tokens; all gameplay flows through [`ws_handler`] with a
//!   Serde-tagged protocol.
//! - Delivery is unicast-by-seat via tokio mpsc (`for_seat`), so each
//!   player receives only what their seat should see (e.g. Battleship
//!   hides the opponent's ships); broadcast is the residual case.
//!
//! Naming contract used throughout: `token` authenticates a seat's WS
//! commands (generated once, never reused after a seat is vacated),
//! `seat` is the 0-based position in the room, `room_id` is the public
//! room identifier minted at creation.

pub mod players;
pub mod ws;
pub mod utils;
pub mod connect4;
pub mod registry;
pub mod domain;
pub mod gamehub;
pub mod battleship;

pub use domain::{traits::*, enums::*, structs::*};
pub use ws::websocket::handler as ws_handler;
pub use ws::{enums::*, structs::*};
pub use utils::generate_token;