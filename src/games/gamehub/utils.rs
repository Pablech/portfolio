//! Token → seat resolution.

use crate::games::{GameLogic, GameRoom};

impl <L: GameLogic> GameRoom<L> {
    /// Finds the seat whose agent currently holds `token`.
    ///
    /// Linear scan is the right tool: rooms hold at most
    /// [`GameLogic::SEATS`] agents. The comparison matches *current*
    /// tokens only — a cleared seat never authenticates an old token,
    /// which is what makes re-claims safe.
    pub(super) fn get_index(&self, token: &str) -> Option<usize> {
         self.agents.iter().position(|a| a.token.as_deref() == Some(token))
    }
}