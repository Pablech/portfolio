//! Connection-time data of the WS layer.

use std::sync::Arc;
use serde::Deserialize;
use tokio::sync::{broadcast, mpsc};

use crate::games::{GameHub, LiveRoom, RoomHandle, ServerMsg};

/// Query parameters of the WS upgrade request.
///
/// The seat token arrives in the query string (`?token=...`) — browsers
/// cannot set headers on WebSocket connects, so the query string is the
/// practical auth channel for a browser-native client.
#[derive(Deserialize)]
pub struct WsParams {
    /// Seat token from `POST /games/rooms` or `/join`; absent = 401.
    pub token: Option<String>,
}

/// One live connection's handles and identity.
///
/// The seat `token` is stored here **on purpose**: [`Session::dispatch`]
/// verifies every inbound `ClientMsg`'s token against it, so a
/// connection can never act on behalf of another seat (impersonation
/// guard). Beyond that check, mid-session handlers use the resolved
/// `seat`; the token's only other use is the cleanup `leave`.
pub struct Session {
    /// Hub (for `exit` at cleanup).
    pub hub: Arc<GameHub>,
    /// The room's type-erased live view (broadcast targets, unicast).
    pub live: Arc<LiveRoom>,
    /// Room lifecycle handle (locked ops delegate here).
    pub room: Arc<dyn RoomHandle>,
    /// Identifier of the attached room.
    pub room_id: String,
    /// Room-wide broadcast producer (chat, announcements).
    pub tx: broadcast::Sender<ServerMsg>,
    /// This session's unicast pipe into its writer task.
    pub out_tx: mpsc::Sender<String>,
    /// Pipe feeding Pong responses into the writer task.
    pub pong_tx: mpsc::Sender<Vec<u8>>,
    /// Attached seat index (resolved once at upgrade).
    pub seat: usize,
    /// Seat token this connection authenticated with at upgrade.
    /// Every inbound message must carry exactly this token; anything
    /// else is rejected in `dispatch` before reaching room logic.
    pub token: String,
}

/// Everything a connection needs, resolved before the socket upgrades.
///
/// Built by the upgrade handler inside the enter/join window and handed
/// to `Session::connection`, which destructures it once.
pub struct SessionParams {
    /// Room identifier.
    pub room_id: String,
    /// Seat token (feeds the session's impersonation guard and the
    /// cleanup `leave` path).
    pub token: String,
    /// Resolved seat index.
    pub seat: usize,
    /// Resolved display name.
    pub joined: String,
    /// Whether chat is active in this room (2+ humans).
    pub chat: bool,
}