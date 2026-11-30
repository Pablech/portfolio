//! Connect Four rules implementation.
//!
//! Three pieces, one per file: [`Conn4Table`] (the board and
//! [`GameLogic`](crate::games::domain::traits::GameLogic) impl),
//! [`COMBS`] (all 69 four-in-a-row windows, precomputed once) and the
//! [`SmartishBrain`](crate::games::SmartishBrain) impl for this game.
//! The module is fully self-contained: nothing outside knows board
//! representation details.
//!
//! Board indexing convention: row-major, 42 cells, row 0 is the *top*
//! (columns fill bottom-up from row 5), columns 0–6.

mod combs;
mod table;
mod brain;

pub use combs::COMBS;
pub use table::Conn4Table;