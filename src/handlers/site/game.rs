//! REST entry points of the games backend.
//!
//! These two handlers are the only games surface besides the WebSocket:
//! they turn HTTP requests into operations on the [`GameHub`] and
//! convert domain errors into [`ApiError`] responses (the frontend
//! renders `data.message` from the structured body). Everything after a
//! successful claim happens over WS with the returned seat token.

use std::{str::FromStr, sync::Arc};
use axum::{Json, extract::{Path, State}, http::StatusCode};

use crate::{games::{CreatedRoom, GameHub, GameKind}, handlers::structs::{ApiError, CreateRoomReq, CreateRoomResp, JoinRoomReq, JoinRoomResp}};

/// Creates a game room — `POST /games/rooms`.
///
/// The requested [`GameKind`] is parsed first; an unknown game id fails
/// with a `400`-mapped [`ApiError`] before any state is touched.
/// Defaults: `vs_cpu` is `true` when absent — room creation always
/// yields a playable opponent immediately unless the caller explicitly
/// asks for a PvP seat to be left open.
///
/// # Errors
///
/// Unknown game id, or domain-level creation failure (e.g. identity
/// validation), mapped through [`ApiError`].
pub async fn create_room(State(hub): State<Arc<GameHub>>,
    Json(req): Json<CreateRoomReq>, ) -> Result<Json<CreateRoomResp>, ApiError> {

    let kind = GameKind::from_str(&req.game).map_err(ApiError::from)?;

    let CreatedRoom { room_id, host_token } = kind
        .create(&hub, req.name, req.fig, req.vs_cpu.unwrap_or(true))?;

    Ok(Json(CreateRoomResp { room_id, token: host_token }))
}

/// Joins an existing room — `POST /games/rooms/:room_id/join`.
///
/// Seats are claimed asynchronously (`claim` awaits internally, e.g.
/// when a departing seat is being reconciled). Joining a finished game
/// resets it and starts a fresh match immediately, without requiring a
/// rematch vote from players already in the room.
///
/// # Errors
///
/// Unknown room id (`404`) or seat-claim rejection (identity/figure
/// conflict, full room), mapped through [`ApiError`].
pub async fn join_room(State(hub): State<Arc<GameHub>>,
    Path(room_id): Path<String>, Json(req): Json<JoinRoomReq>,
    ) -> Result<Json<JoinRoomResp>, ApiError> {

    let room = hub.get_room(&room_id)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("Sala {} inexistente", room_id)))?;

    let seat = room.claim(req.name, req.fig).await?;

    Ok(Json(JoinRoomResp { token: seat.token, joined: seat.joined, room_id: seat.room_id }))
}