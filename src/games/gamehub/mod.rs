//! Hub and room lifecycle: creation, presence, gameplay and delivery.
//!
//! One `GameRoom<L>` is split across files by responsibility, all
//! `pub(super)` impls composing into the single [`crate::games::RoomHandle`]
//! implementation in [`room`]:
//!
//! - [`hub`]: [`crate::games::GameHub`] — room creation, map of live rooms, orphan
//!   reaping and the seat-grace watchdog loop.
//! - [`live`]: [`crate::games::LiveRoom`] — delivery primitives (unicast per seat,
//!   broadcast, idempotent detach).
//! - [`room`]: the [`crate::games::RoomHandle`] impl — one mutex acquisition per
//!   operation, delegating straight to the `pub(super)` methods below.
//! - [`presence`]: seat identity — join info, claims, leaves/quits,
//!   chat policy and the seat-grace sweep.
//! - [`moves`]: gameplay — move application, CPU chaining, win/draw
//!   resolution, rematch voting and its timeout sweep.
//! - [`state`]: per-seat view projection ([`crate::games::GameState::for_seat`]).
//! - [`utils`]: token → seat index lookup.
//!
//! Locking discipline: every room operation takes the room's tokio
//! [`tokio::sync::Mutex`] exactly once and does all its work inside; methods never
//! call each other across the lock boundary.

pub mod room;
pub mod presence;
pub mod moves;
pub mod utils;
pub mod hub;
pub mod live;
pub mod state;