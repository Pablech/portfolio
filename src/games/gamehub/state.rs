//! Per-seat projection of game states.
//!
//! [`GameState::for_seat`] is the last step before serialization: it
//! collapses a possibly-multi-view `output` column (produced by
//! [`GameRoom::outputs`](super::presence)) into the single view
//! addressed to one seat. Single-element outputs (shared-board games)
//! are replicated to everyone; multi-element ones are picked by seat
//! index, defaulting to an empty frame for detached/out-of-range seats
//! rather than panicking.

use crate::games::{GameState, MoveOutcome};

impl GameState {
    /// Projects this state onto one seat's point of view.
    ///
    /// Identity fields (`winner`, `next_player`, errors, join info) pass
    /// through untouched — only board renderings are seat-private.
    pub fn for_seat(&self, seat: usize) -> GameState {
        let pick = |outs: &Vec<String>| {
            let view = if outs.len() == 1 {
                outs[0].clone()
            } else {
                outs.get(seat).cloned().unwrap_or_default()
            };
            vec![view]
        };

        match self {
            GameState::State(MoveOutcome::Continue { output, next_player }) => {
                GameState::State(MoveOutcome::Continue { output: pick(output), next_player: next_player.clone() })
            }
            GameState::State(MoveOutcome::Win { output, winner }) => {
                GameState::State(MoveOutcome::Win { output: pick(output), winner: winner.clone() })
            }
            GameState::State(MoveOutcome::Draw { output }) => {
                GameState::State(MoveOutcome::Draw { output: pick(output) })
            }
            _ => self.clone(),
        }
    }
}