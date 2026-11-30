//! Domain vocabulary: the protocol, traits and shared structures of the
//! games backend.
//!
//! Three layers, deliberately kept apart:
//!
//! - [`enums`]: the wire protocol. Every cross-boundary message is one
//!   of these Serde-tagged enums ([`enums::ClientMsg`] inbound, [`enums::ServerMsg`]
//!   outbound) plus the game-state vocabulary ([`crate::games::GameState`],
//!   [`enums::MoveOutcome`], [`crate::games::GameError`]). JSON shapes are documented
//!   per-variant — this is the single source of truth the frontend
//!   serializes against.
//! - [`traits`]: the abstraction seams. [`crate::games::GameLogic`] (rules of a game,
//!   as a table type), [`crate::games::CpuBrain`] (seat-level opponent strategy) and
//!   [`crate::games::RoomHandle`] (the lifecycle interface the hub drives per room).
//! - [`structs`]: shared state carriers — agents, rooms and the hub
//!   itself.
//!
//! Design rule: structs here carry state, traits here carry behaviour,
//! enums here carry protocol. Any logic combining the three lives in
//! `gamehub`/`ws`, never in this module.

pub mod enums;
pub mod structs;
pub mod traits;