//! Transport-level enums and the [`GameError`] ↔ HTTP bridge.
//!
//! [`Frame`] and [`Flow`] are the pump's control vocabulary — they
//! classify what arrived from the socket and what the pump should do
//! next, keeping the read loop free of scattered `match` booleans.
//!
//! The [`GameError::code`] table is the *single* source of truth for the
//! numeric codes both consumers derive from it: `WsError` (transport
//! path) and `ApiError` (REST path, via `From<GameError>` in
//! `handlers::structs`). Adding a `GameError` variant without a code arm
//! is a compile error — the mapping is exhaustive by construction.

use axum::http::StatusCode;

use crate::games::{GameError, WsError};

/// Classification of one inbound WebSocket frame.
pub enum Frame {
    /// A text payload, the only data-bearing medium of the protocol.
    Text(String),
    /// A frame consumed internally (ping/pong/binary rejection); the
    /// pump continues without dispatching.
    Skip,
    /// Socket closed or errored; the pump terminates.
    Close,
}

/// What the dispatch step decided about the session's continuation.
#[derive(PartialEq)]
pub enum Flow {
    /// Session continues reading frames.
    Continue,
    /// Session ends deliberately (a valid quit was processed).
    Close,
}

impl GameError {
    /// HTTP-equivalent status code of this domain error.
    ///
    /// Semantics: joining with bad credentials is `403` (known room,
    /// forbidden seat), acting out of turn / on a finished game is
    /// `409` (conflict with the game state), malformed input is `422`
    /// (parseable request, invalid content), unknown references are
    /// `404`, and protocol misuse is `400`.
    pub fn code(&self) -> u16 {
        match self {
            GameError::ErrorJoin(_) => 403,
            GameError::ErrorMove(_) => 409,
            GameError::ErrorValidation(_) => 422,
            GameError::ErrorNotFound(_) => 404,
            GameError::ErrorProtocol(_) => 400,
        }
    }

    /// The user-facing message carried by this error.
    pub fn erro(&self) -> &str {
        match self {
            GameError::ErrorJoin(m) => m,
            GameError::ErrorMove(m) => m,
            GameError::ErrorValidation(m) => m,
            GameError::ErrorNotFound(m) => m,
            GameError::ErrorProtocol(m) => m,
        }
    }

    /// Pairs the code and message for both error consumers.
    pub fn as_tuple(&self) -> (u16, &str) {
        (self.code(), self.erro())
    }
}

impl From<GameError> for WsError {
    /// Bridges a domain error into a transport-level `WsError`; unknown
    /// codes degrade to `500` rather than being invented per call site.
    fn from(e: GameError) -> Self {
        let (code, err) = e.as_tuple();
        WsError(
            StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            err.to_string(),
        )
    }
}