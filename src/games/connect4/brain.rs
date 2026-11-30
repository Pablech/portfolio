//! The Connect Four flavor of [`SmartishBrain`].
//!
//! Decision ladder, in priority order:
//!
//! 1. **Win now** — any legal move completing this brain's four wins
//!    outright.
//! 2. **Block** — any legal move giving the opponent a win is taken,
//!    even out of turn priority; with 2 seats one blocking move is
//!    always sufficient.
//! 3. **Random** — no lookahead, no center-column bias: the brain plays
//!    legal, greedy-1-ply and nothing more. Deliberate — the shipped
//!    difficulty is "hard to exploit, easy to beat with tactics", not
//!    minimax; the `CpuBrain` seam is where a stronger engine slots in
//!    without touching the room.
//!
//! Both scans use the board's [`Conn4Table::is_win_with`] simulation, so
//! the brain holds no mutable access and no game-specific shortcuts.

use rand::seq::SliceRandom;

use crate::games::{CpuBrain, SmartishBrain, connect4::Conn4Table};

impl CpuBrain<Conn4Table> for SmartishBrain {
    /// Picks per the win-now → block → random ladder; see module docs.
    ///
    /// # Panics
    ///
    /// Panics on an empty `legal` slice — the room only consults brains
    /// while moves exist (a full board ends the game first), so an empty
    /// list is a room bug, surfaced loudly.
    fn choose(&self, table: &Conn4Table, legal: &[usize], me: u8) -> usize {
        let opp = if me == 1 { 2 } else { 1 };

        for &mv in legal {
            if table.is_win_with(mv, me) {
                return mv;
            }
        }

        for &mv in legal {
            if table.is_win_with(mv, opp) {
                return mv;
            }
        }

        *legal.choose(&mut rand::thread_rng())
            .expect("sem movimentos legais")
    }
}