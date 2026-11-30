//! [`LiveRoom`] delivery primitives.
//!
//! All outbound traffic to connected WS sessions flows through here.
//! Fan-out is seat-aware: [`LiveRoom::broadcast_state`] projects the
//! state through [`GameState::for_seat`] per destination, so each seat
//! receives only its own view in the same logical broadcast. The
//! `actor` parameter threads the originating `req_id` back to its
//! requester — only that seat's frame carries it.

use tokio::sync::mpsc;

use crate::games::{GameState, LiveRoom, ServerMsg};

impl LiveRoom {
    /// Registers a session's unicast pipe for `seat`.
    pub fn attach_seat(&self, seat: usize, tx: mpsc::Sender<String>) {
        self.seats.insert(seat, tx);
    }

    /// Removes a session's pipe unconditionally.
    pub fn detach_seat(&self, seat: usize) {
        self.seats.remove(&seat);
    }

    /// Pushes one game state to every attached seat, each receiving its
    /// own projected view.
    ///
    /// `actor = Some((seat, req_id))` embeds `req_id` in that seat's
    /// frame only. Delivery failures are swallowed: a dead receiver is
    /// the detach path's job, not the broadcaster's.
    pub async fn broadcast_state(&self, state: &GameState, actor: Option<(usize, Option<String>)>) {
        for (seat, tx) in self.seat_targets(usize::MAX) {
            let req_id = match actor {
                Some((actor_seat, ref rid)) if actor_seat == seat => rid.clone(),
                _ => None,
            };
            if let Ok(json) = serde_json::to_string(&ServerMsg::State {
                state: state.for_seat(seat), req_id,
            }) {
                let _ = tx.send(json).await;
            }
        }
    }

    /// Pushes one message to a single seat, ignoring absence/dead pipe.
    pub async fn send_to_seat(&self, seat: usize, msg: &ServerMsg) {
        if let Some(tx) = self.seats.get(&seat) {
            let tx = tx.value().clone();
            if let Ok(json) = serde_json::to_string(msg) {
                let _ = tx.send(json).await;
            }
        }
    }

    /// Snapshot of all attached seats' pipes, minus `exclude`.
    pub fn seat_targets(&self, exclude: usize) -> Vec<(usize, mpsc::Sender<String>)> {
        self.seats.iter()
            .filter(|e| *e.key() != exclude)
            .map(|e| (*e.key(), e.value().clone()))
            .collect()
    }

    /// Removes the pipe for `seat` only if it is still the same channel.
    ///
    /// Guards the disconnect race: a seat that reconnected before its
    /// old session's cleanup ran keeps the *new* pipe — the stale one is
    /// discarded instead of unplugging the fresh connection.
    pub fn detach_if_same(&self, seat: usize, tx: &mpsc::Sender<String>) {
        self.seats.remove_if(&seat, |_k, existing| existing.same_channel(tx));
    }
}