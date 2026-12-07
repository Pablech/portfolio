//! The Connect Four board and its [`GameLogic`] implementation.
//!
//! Representation: fixed `[Option<u8>; 42]` (row-major, `None` = empty,
//! `Some(1)`/`Some(2)` = seat figures) — a flat array over heap
//! allocation, so board copies (used by the brain's simulation) are
//! 42-bytes cheap and win checks are byte comparisons.
//!
//! `last_mv` exists purely for rendering: the backend highlights the
//! opponent's last placed piece in the board text itself (a colored
//! `<span>`), so the frontend needs zero board intelligence.

use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use std::fmt::Write as _;

use crate::games::{Agent, GameError, GameLogic, connect4::COMBS};

/// Total cells: 6 rows × 7 columns.
const CELLS: usize = 42;
/// CSS color of the last-move highlight in board output.
const LAST: &str = "red";

/// The Connect Four board state.
///
/// Serialized with a fixed-size array schema (no padding/length
/// framing) via `serde_with`, keeping snapshots compact and stable.
#[serde_as]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Conn4Table {
    /// Cell occupancy by seat figure id (1/2), row-major, top row first.
    #[serde_as(as = "[_; CELLS]")]
    pub cells: [Option<u8>; CELLS],
    /// Flat index of the most recent placement (render hint only).
    pub last_mv: Option<usize>,
}

impl Default for Conn4Table {
    /// Empty board, no last move.
    fn default() -> Self {
        Self { cells: [None; CELLS], last_mv: None, }
    }
}

impl Conn4Table {
    /// Converts 0-based (row, col) to the flat cell index.
    fn cell_indx(row: usize, col: usize) -> usize {
        row * 7 + col
    }

    /// Whether a column accepts a piece (its top cell is still empty).
    fn col_free(&self, col: usize) -> bool {
        self.cells[Self::cell_indx(0, col)].is_none()
    }

    /// Would `player` win by playing at `mv`?
    ///
    /// Cheap lookahead: clones the 42-byte board, applies the move and
    /// runs the win check. Used by the CPU brain (win-now/block
    /// detection) without granting it access to mutation.
    pub fn is_win_with(&self, mv: usize, player: u8) -> bool {
        let mut sim = self.clone();
        if sim.place(mv, player).is_ok() {
            sim.check_win(player)
        } else {
            false
        }
    }
}

impl GameLogic for Conn4Table {
    const SEATS: usize = 2;

    /// Fresh empty board.
    fn new() -> Self where Self: Sized {
        Self::default()
    }

    /// Columns whose top cell is free, as 0-based indices.
    fn legal_moves(&self) -> Vec<usize> {
        (0..7).filter(|&c| self.col_free(c)).collect()
    }

    /// Drops `player`'s piece into column `mv`, falling to the lowest
    /// free row.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] when the column is full. Out-of-range
    /// columns never get here in practice (input parsing rejects them
    /// earlier), and `col_free ⇒ some empty row` makes the loop's end
    /// unreachable.
    fn place(&mut self, mv: usize, player: u8) -> Result<(), GameError> {
        if !self.col_free(mv) {
            return Err(GameError::ErrorMove("Coluna cheia".to_string()));
        }

        for row in (0..6).rev() {
            let indx = Self::cell_indx(row, mv);
            if self.cells[indx].is_none() {
                self.cells[indx] = Some(player);
                self.last_mv = Some(row * 7 + mv);
                return Ok(());
            }
        }
        unreachable!()
    }

    /// Win check: any of the 69 windows fully owned by `fig`.
    fn check_win(&self, fig: u8) -> bool {
        for comb in COMBS.iter() {
            if comb.iter().all(|&i| self.cells[i] == Some(fig)) {
                return true;
            }
        }
        false
    }

    /// Draw check: every cell occupied.
    fn check_draw(&self) -> bool {
        self.cells.iter().all(|c| c.is_some())
    }

    /// Renders the board, both player legends and column numbers.
    ///
    /// Seat argument is ignored — Connect 4 is a shared-output game
    /// (`shared_output` returns `true`), every seat sees the same
    /// board. The last-placed piece is wrapped in a colored span (see
    /// [`LAST`]) so the frontend prints it highlighted without parsing.
    fn output(&self, players: &[Agent], seat: &Option<usize>) -> String {
        let _ = seat;
        let mut out = String::with_capacity(1024);

        write!(out,
            "JOGADOR 1: {} = {}\nJOGADOR 2: {} = {}\n  1   2   3   4   5   6   7\n",
            players[0].name, players[0].fig,
            players[1].name, players[1].fig,
        ).expect("write em String");

        for row in 0..6 {
            out.push('|');
            for col in 0..7 {
                let indx = row * 7 + col;
                let last = self.last_mv == Some(indx);
                let fig = match self.cells[indx] {
                    Some(1) => players[0].fig,
                    Some(2) => players[1].fig,
                    _ => ' ',
                };
                if last {
                    write!(out, "<span style=\"color:{LAST};\">{fig:^3}</span>")
                        .expect("write em String");
                } else {
                    write!(out, "{fig:^3}").expect("write em String");
                }
                out.push('|');
            }
            out.push('\n');
        }
        out
    }

    /// Connect 4 is a shared-view game: one rendering for all seats.
    fn shared_output(&self) -> bool {
        true
    }

    /// Parses a column number as typed by humans: 1–7, converted to the
    /// internal 0-based index.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] for non-numeric input and zero
    /// (columns start at 1).
    fn parse_input(input: &str) -> Result<usize, GameError> {
        let mv: usize = input.trim().parse::<usize>()
            .map_err(|_| GameError::ErrorMove(format!("entrada {} inválida", input)))?;

        let mv = mv.checked_sub(1)
            .ok_or_else(|| GameError::ErrorMove("coluna começa em 1".into()))?;
        Ok(mv)
    }

    /// Human label of a move: the 1-based column number.
    fn move_label(mv: usize) -> String {
        format!("{}", mv + 1)
    }

    /// Plain rotation: `(turn + 1) % seats`.
    fn next_turn(&self, current_turn: usize, num_seats: usize) -> usize {
        (current_turn + 1) % num_seats
    }
}
