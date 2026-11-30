//! The [`RoomHandle`] implementation: one lock acquisition per op.
//!
//! This is the *only* place where locking meets the room logic. Every
//! method takes the mutex, calls the corresponding `pub(super)` method
//! from [`super::presence`]/[`super::moves`]/[`super::utils`], and releases — no nested
//! locking, no awaiting inside the critical section (the delegate
//! methods are sync). Games never implement this trait themselves.

use tokio::sync::Mutex;

use crate::{games::{
    ExpiredRematch, ExpiredSeat, GameState, PlayResult, domain::{enums::GameError, structs::GameRoom,
    traits::{GameLogic, RoomHandle}},
}, handlers::structs::ClaimedSeat};

#[async_trait::async_trait]
impl <L: GameLogic> RoomHandle for Mutex<GameRoom<L>> {
    /// See [`GameRoom::seat_info`](super::presence) — join
    /// confirmation, seat-grace recovery, idempotent replay.
    async fn join(&self, token: &str, req_id: Option<&str>) -> Result<GameState, GameError> {
        let mut room = self.lock().await;

        room.seat_info(token, req_id)
    }

    /// See [`GameRoom::apply_moves`](super::moves).
    async fn play(&self, token: &str, input: &str, req_id: Option<&str>) -> Result<PlayResult, GameError> {
        let mut room = self.lock().await;

        room.apply_moves(token, input, req_id)
    }

    /// See [`GameRoom::vote_rematch`](super::moves).
    async fn rematch(&self, token: &str, accept: bool, req_id: Option<&str>) -> Result<PlayResult, GameError> {
        let mut room = self.lock().await;

        room.vote_rematch(token, accept, req_id)
    }

    /// See [`GameRoom::claim_seat`](super::presence) — vacancy
    /// selection, identity resolution, fresh-token minting.
    async fn claim(&self, name: Option<String>, fig: Option<char>) -> Result<ClaimedSeat, GameError> {
        let mut room = self.lock().await;

        room.claim_seat(name, fig)
    }

    /// See [`GameRoom::snapshot_state`](super::moves) — the only
    /// read-only handle method (takes the lock shared… via `lock()`,
    /// tokio's single mutex is exclusive even here).
    async fn snapshot(&self) -> GameState {
        let room = self.lock().await;

        room.snapshot_state()
    }

    /// See [`GameRoom::chat_line`](super::presence) — validation
    /// and per-seat rate limiting; delivery happens at the WS layer.
    async fn chat(&self, token: &str, text: &str) -> Result<String, GameError> {
        let mut room = self.lock().await;

        room.chat_line(token, text)
    }

    /// See [`GameRoom::mark_left`](super::presence) — starts the
    /// seat-grace countdown without freeing the seat yet.
    async fn leave(&self, token: &str) -> Result<String, GameError> {
        let mut room = self.lock().await;

        room.mark_left(token)
    }

    /// See [`GameRoom::vacate_seat`](super::presence) — frees the
    /// seat immediately, no grace.
    async fn quit(&self, token: &str) -> Result<String, GameError> {
        let mut room = self.lock().await;

        room.vacate_seat(token)
    }

    /// See [`GameRoom::expire_inactive_seat`](super::presence).
    async fn check_seat_grace(&self) -> Option<ExpiredSeat> {
        let mut room = self.lock().await;

        room.expire_inactive_seat()
    }

    /// See [`GameRoom::expire_rematch_if_due`](super::moves).
    async fn check_rematch_timeout(&self) -> Option<ExpiredRematch> {
        let mut room = self.lock().await;

        room.expire_rematch_if_due()
    }
}