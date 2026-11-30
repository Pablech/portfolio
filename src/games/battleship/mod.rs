//! Battleship rules implementation.
//!
//! Mirrors [`crate::games::connect4`]'s structure: [`BattleShipTable`]
//! (board + [`GameLogic`](crate::games::domain::traits::GameLogic) impl),
//! placement utilities and the [`SmartishBrain`](crate::games::SmartishBrain)
//! density/target-mode impl.
//!
//! Key differences from Connect 4:
//!
//! - **Hidden information**: each seat owns a private `AgentSea` whose
//!   ships the opponent must not see; `output` is seat-projected and
//!   `shared_output` is `false` — delivery rides the per-seat unicast.
//! - **Board generation**: seas are randomly dealt by the backend at
//!   lifecycle hooks (host seated → host sea; table full → guest sea,
//!   guaranteed different from the host's), never placed by players.
//! - **Extra turn on hit**: a hit keeps the turn (`next_turn`); misses
//!   rotate. Classic Battleship pacing.
//!
//! Grid conventions: 10×10 flat, row-major. Coordinates are `A-J`
//! (rows) + `0-9` (cols), e.g. `B3` = row 1, col 3 = flat index 13.

mod brain;
mod table;
mod utils;

pub use table::*;
pub use utils::*;