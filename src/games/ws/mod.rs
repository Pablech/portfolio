//! WebSocket transport layer of the games backend.
//!
//! Split by responsibility:
//!
//! - [`websocket`]: the upgrade handler and the per-connection session
//!   pump (writer task, frame decoding, dispatch loop, cleanup).
//! - [`structs`]: connection-time data ([`crate::games::WsParams`], [`crate::games::Session`],
//!   [`crate::games::SessionParams`]).
//! - [`enums`]: the transport micro-protocol ([`crate::games::Frame`], [`crate::games::Flow`]) and
//!   the [`crate::games::GameError`] → HTTP-code bridge shared with `ApiError`.
//!
//! Session model: one WS connection = one attached seat. The room's
//! state is *not* re-fetched per frame; instead the session subscribes
//! to the room's broadcast bus and additionally maintains a private
//! unicast pipe, so seat-projected frames and room-wide announcements
//! arrive interleaved but ordered per seat.

pub mod websocket;
pub mod structs;
pub mod enums;