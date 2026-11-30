//! The Battleship board and its [`GameLogic`] implementation.
//!
//! Data model: the table holds **two** [`AgentSea`]s, one per seat — and
//! the twist is whose data lives where. Each sea stores the ships *of
//! its own side* but the shots **against the other side**: firing at
//! your foe mutates `tables[foe]` (their `shots`/`hits`), so "my hits"
//! live in my *foe's* sea. This inversion keeps per-seat state in one
//! struct and makes `check_win` a single `remaining() == 0` read.
//!
//! Lifecycle: seas are empty until the hooks fire — `on_host_seated`
//! deals the host's sea, `on_table_full` deals the guest's (rejected and
//! re-dealt until it differs from the host's). Until `started()` both
//! sides exist, `place` refuses with "aguardando oponente" and
//! win/draw checks short-circuit false.
//!
//! Rendering alphabet: `~` water, `+` own intact ship, `X` hit,
//! `' '` miss, `†` cell of a *fully sunk* ship. The last shot on each
//! side is highlighted red — the backend paints it, the frontend prints.

use std::{ops::Index, fmt::Write as _};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_with::serde_as;

use crate::games::{Agent, GameError, GameLogic, battleship::utils::{area_clear, ship_cells}};

/// Grid edge length (10×10 board).
pub const GRID: usize = 10;
/// Total cells: 100.
pub const CELLS: usize = GRID * GRID;

/// The fleet manifest: `(ship id, size, display name)`, indexed by
/// `id - 1`. Ids double as the `ships[]` cell marker.
pub const FLEET: [(u8, u8, &str); 6] = [
    (1, 5, "Porta-aviões"),
    (2, 4, "Navio-tanque"),
    (3, 3, "Contratorpedeiro A"),
    (4, 3, "Contratorpedeiro B"),
    (5, 2, "Submarino A"),
    (6, 2, "Submarino B"),
];

/// CSS color of last-shot highlights.
const LAST: &str = "red";

/// One side's complete sea: their fleet, shots taken *against* them and
/// cumulative per-ship hits.
///
/// Fixed-size arrays throughout (via `serde_with`) keep the type
/// `Copy` and snapshots compact — the brain clones whole seas for its
/// simulations at zero allocation cost.
#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, Copy)]
pub struct AgentSea {
    /// Ship id per cell (`0` = water), the fleet of *this* side.
    #[serde_as(as = "[_; CELLS]")]
    pub ships: [u8; CELLS],
    /// Shots received per cell: `None` = untouched, `Some(true)` = hit,
    /// `Some(false)` = miss.
    #[serde_as(as = "[_; CELLS]")]
    pub shots: [Option<bool>; CELLS],
    /// Accumulated hits per ship, indexed by `FLEET` position (`id - 1`).
    pub hits: [u8; 6],
    /// Flat index of this side's most recent shot (rendering only).
    pub last_move: Option<usize>,
}

/// The whole board: one [`AgentSea`] per seat, seat-indexed.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[derive(Default)]
pub struct BattleShipTable {
    /// Seas per seat: `tables[seat]` holds that seat's fleet and the
    /// shots landing on it.
    pub tables: [AgentSea; 2],
}

impl Index<usize> for BattleShipTable {
    type Output = AgentSea;
    /// Sea access by seat index — `table[seat]` is that seat's sea.
    fn index(&self, index: usize) -> &Self::Output {
        &self.tables[index]
    }
}

impl Default for AgentSea {
    /// Water everywhere, no shots, no hits.
    fn default() -> Self {
        Self { ships: [0; CELLS], shots: [None; CELLS], hits: [0; 6], last_move: None }
    }
}

impl AgentSea {
    /// Ships not yet fully hit (the fleet still afloat).
    pub fn remaining(&self) -> u8 {
        FLEET.iter().enumerate()
            .filter(|&(i, &(_, size, _))| self.hits[i] < size)
            .count() as u8
    }

    /// Deals a random legal fleet under the no-touch rule
    /// ([`area_clear`]).
    ///
    /// Strategy: for each ship (largest first — see [`FLEET`] order),
    /// enumerate *all* legal placements and pick one uniformly. When a
    /// ship cannot fit (extremely rare with the no-touch rule at fleet
    /// sizes here), the whole sea is discarded and re-dealt — bounded
    /// in practice, and correctness beats cleverness.
    pub fn random<R: rand::Rng>(rng: &mut R) -> Self {
        loop {
            let mut sea = Self::default();
            let mut ok = true;
            for &(id, size, _) in &FLEET {
                let mut cands = Vec::new();
                for anchor in 0..CELLS {
                    for vertical in [false, true] {
                        let (row, col) = (anchor / GRID, anchor % GRID);
                        let fits = if vertical {
                            row + size as usize <= GRID
                        } else {
                            col + size as usize <= GRID
                        };
                        if fits {
                            let cells = ship_cells(anchor, size, vertical);
                            if area_clear(&sea, &cells) {
                                cands.push((anchor, vertical));
                            }
                        }
                    }
                }
                match cands.choose(rng) {
                    Some(&(anchor, vertical)) => {
                        for c in ship_cells(anchor, size, vertical) {
                            sea.ships[c] = id;
                        }
                    }
                    None => { ok = false; break; }
                }
            }
            if ok {
                return sea;
            }
        }
    }
}

impl BattleShipTable {
    /// Whether both fleets exist (host seated + guest dealt), i.e. the
    /// shooting phase may begin. Guards `place` and short-circuits the
    /// win check.
    pub fn started(&self) -> bool {
        self.tables.iter().all(|s| s.ships.iter().any(|&id| id!= 0))
    }

    /// Deals the host's sea (seat 0) — fires via `on_host_seated`.
    pub fn deal_host(&mut self, rng: &mut impl rand::Rng) {
        self.tables[0] = AgentSea::random(rng);
    }

    /// Deals the guest's sea (seat 1), re-dealing until it differs from
    /// the host's. Two identical boards would leak information through
    /// deduction and break the spirit of the game; the comparison is a
    /// byte-array equality over the ship maps.
    pub fn deal_guest(&mut self, rng: &mut impl rand::Rng) {
        loop {
            let sea = AgentSea::random(rng);
            if sea.ships != self.tables[0].ships {
                self.tables[1] = sea;
                break;
            }
        }
    }

    /// Own-grid glyph: water, own intact ship, hit, miss — the seat's
    /// full private view of *their own* sea.
    fn my_cell(&self, seat: usize, c: usize) -> char {
        let me = &self.tables[seat];
        match me.shots[c] {
            Some(true)  => 'X',
            Some(false) => ' ',
            None if me.ships[c] != 0 => '+',
            _ => '~',
        }
    }

    /// Enemy-grid glyph: reveals only shot outcomes — untouched cells are
    /// water even over enemy ships, `†` marks cells of sunk ships
    /// (post-mortem knowledge), `X` live hits.
    fn foe_cell(&self, seat: usize, c: usize) -> char {
        let foe = &self.tables[1 - seat];
        match foe.shots[c] {
            None => '~',
            Some(false) => ' ',
            Some(true) => {
                let id = foe.ships[c];
                let (_, size, _) = FLEET[(id - 1) as usize];
                if foe.hits[(id - 1) as usize] >= size { '†' } else { 'X' }
            }
        }
    }

    /// Writes a glyph, wrapped in the highlight span when `hot`.
    fn render_hot(out: &mut String, base: char, hot: bool) {
        if hot {
            write!(out, "<span style=\"color:{LAST};\">{base}</span>")
                .expect("write em String");
        } else {
            out.push(base);
        }
    }

    /// Own-grid highlight: cells of own sunk ships + the foe's last
    /// shot against me (the incoming attack worth watching).
    fn my_hot(&self, seat: usize, c: usize, last: Option<usize>) -> bool {
        let me = &self.tables[seat];
        if me.shots[c] == Some(true) {
            let id = me.ships[c];
            let (_, size, _) = FLEET[(id - 1) as usize];
            if me.hits[(id - 1) as usize] >= size { return true; }
        }
        last == Some(c)
    }

    /// Enemy-grid highlight: sunk-ship cells + my last outgoing shot.
    fn foe_hot(&self, seat: usize, c: usize, last: Option<usize>) -> bool {
        self.foe_cell(seat, c) == '†' || last == Some(c)
    }

    /// Human coordinate of a flat index: `A-J` row letter + `0-9` col.
    fn coord(c: usize) -> String {
        format!("{}{}", (b'A' + (c / GRID) as u8) as char, c % GRID)
    }

    /// Parses exactly two characters: row letter `A-J` + col digit
    /// `0-9` (columns are zero-based on the wire, matching the header
    /// row printed by `output`). Case-insensitive, whitespace-tolerant.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] for anything that is not exactly one
    /// letter in range followed by one digit in range.
    fn parse_coord(raw: &str) -> Result<usize, GameError> {
        let s = raw.trim().to_ascii_uppercase();
        let mut it = s.chars();
        let (row, col) = match (it.next(), it.next()) {
            (Some(r), Some(c)) if it.next().is_none() => (r, c),
            _ => return Err(GameError::ErrorMove(
                "Formato inválido. Use letra (A-J) + número (0-9), ex: B3".into(),
            )),
        };

        let row_idx = match row {
            'A'..='J' => (row as u8 - b'A') as usize,
            _ => return Err(GameError::ErrorMove(
                "Linha inválida: use A a J".into(),
            )),
        };
        let col_idx = match col.to_digit(10) {
            Some(d) if d < 10 => d as usize,
            _ => return Err(GameError::ErrorMove(
                "Coluna inválida: use 0 a 9".into(),
            )),
        };

        Ok(row_idx * GRID + col_idx)
    }
}

impl GameLogic for BattleShipTable {
    const SEATS: usize = 2;

    /// Empty table — seas arrive via the lifecycle hooks, not here.
    fn new() -> Self where Self: Sized {
        Self::default()
    }

    /// Cells either side has *not yet* shot at their foe.
    ///
    /// Symmetric on purpose: the room gates moves by turn and validates
    /// double-shots in `place` with a per-seat message, so this list
    /// stays a coarse legality filter shared by both directions.
    fn legal_moves(&self) -> Vec<usize> {
        (0..CELLS).filter(|&c| {
            self.tables[0].shots[c].is_none() || self.tables[1].shots[c].is_none()
        }).collect()
    }

    /// Resolves one shot at flat cell `mv` from seat `player - 1`.
    ///
    /// Bookkeeping lands on the foe's sea: their `shots[cell]` records
    /// hit/miss, their `hits[ship]` accumulates on hit, and the
    /// shooter's `last_move` stamps for rendering. Draw impossibility:
    /// hits never fill the board, misses can — games end by fleet
    /// destruction, never by exhaustion.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] for out-of-range cells, shooting before
    /// both fleets exist, and re-shooting an already-targeted cell.
    fn place(&mut self, mv: usize, player: u8) -> Result<(), GameError> {
        if mv >= CELLS {
            return Err(GameError::ErrorMove("Cell deve ser menor que 100".to_string()));
        }

        let seat = player as usize - 1;
        let foe = 1 - seat;

        if !self.started() {
            return Err(GameError::ErrorMove("partida ainda não começou — aguardando oponente".into()));
        }

        if self.tables[foe].shots[mv].is_some() {
            return Err(GameError::ErrorMove(format!("já atirou nesta célula: {}", Self::move_label(mv))));
        }

        let hit = self.tables[foe].ships[mv] != 0;
        self.tables[foe].shots[mv] = Some(hit);
        self.tables[seat].last_move = Some(mv);

        if hit {
            let id = self.tables[foe].ships[mv];
            self.tables[foe].hits[(id - 1) as usize] += 1;
        }

        Ok(())
    }

    /// Victory = the *opponent's* fleet fully destroyed. The `fig`
    /// parameter doubles as the winner's seat id (`fig = seat + 1`).
    fn check_win(&self, fig: u8) -> bool {
        if !self.started() { return false; }
        let foe = 1 - (fig as usize - 1);
        self.tables[foe].remaining() == 0
    }

    /// Battleship has no draw condition — always `false`.
    fn check_draw(&self) -> bool {
        false
    }

    /// Side-by-side dual-board rendering, strictly seat-projected.
    ///
    /// Left board: the seat's own sea (ships visible). Right board: the
    /// foe's shot outcomes only (ships hidden until sunk, then `†`).
    /// Highlights the incoming last shot on the own board and the
    /// outgoing last shot on the foe board; footer summarizes both
    /// fleets' remaining counts. Spectator rendering (`None`) is
    /// deliberately empty — there is no fair omniscient view.
    fn output(&self, players: &[Agent], seat: &Option<usize>) -> String {
        let _ = players;
        let Some(s) = seat else { return String::new(); };
        let my_last = self.tables[*s].last_move;
        let foe_last = self.tables[1 - s].last_move;

        let mut out = String::new();
        out.push_str("Seu mar                    Mar do inimigo\n");
        out.push_str("   0 1 2 3 4 5 6 7 8 9        0 1 2 3 4 5 6 7 8 9\n");

        let mut mine = String::with_capacity(GRID * 2 + 2);
        let mut theirs = String::with_capacity(GRID * 2 + 2);

        for row in 0..GRID {
            let label = (b'A' + row as u8) as char;
            mine.clear();
            theirs.clear();
            mine.push(label);
            mine.push(' ');
            theirs.push(label);
            theirs.push(' ');

            for col in  0..GRID {
                let c = row * GRID + col;
                mine.push(' ');
                Self::render_hot(&mut mine, self.my_cell(*s, c), self.my_hot(*s, c, foe_last));
                theirs.push(' ');
                Self::render_hot(&mut theirs, self.foe_cell(*s, c), self.foe_hot(*s, c, my_last));
            }
            out.push_str(&mine);
            out.push_str("     ");
            out.push_str(&theirs);
            out.push('\n');
        }

        out.push('\n');

        if let Some(m) = my_last {
            let result = if self.tables[1 - s].shots[m] == Some(true) { "acertou" } else { "água" };
            writeln!(out, "Seu último tiro: {} ({result})", Self::coord(m))
                .expect("write em String");
        }
        if let Some(f) = foe_last {
            writeln!(out, "Último tiro do inimigo: {}", Self::coord(f))
                .expect("write em String");
        }
        writeln!(out, "Frota — você: {}, inimigo: {}", self.tables[*s].remaining(), self.tables[1 - s].remaining())
            .expect("write em String");

        out
    }

    /// Hidden-information game: every seat sees its own projection.
    fn shared_output(&self) -> bool {
        false
    }

    /// Coordinate grammar: see [`BattleShipTable::parse_coord`].
    fn parse_input(input: &str) -> Result<usize, GameError> {
        Self::parse_coord(input)
    }

    /// Coordinate label — the exact inverse of `parse_input` (note the
    /// deliberate pairing: error messages echo input in input grammar).
    fn move_label(mv: usize) -> String {
        format!("{}{}", (b'A' + (mv / GRID) as u8) as char, mv % GRID)
    }

    /// Hook (host creation): deal the host's fleet immediately.
    fn on_host_seated(&mut self) {
        self.deal_host(&mut rand::thread_rng());
    }

    /// Hook (table full / reset): deal the guest's fleet, distinct from
    /// the host's.
    fn on_table_full(&mut self) {
        self.deal_guest(&mut rand::thread_rng());
    }

    /// Turn policy: a hit keeps the turn; a miss rotates. `current_turn`
    /// is the seat that just played (checked via their own `last_move`
    /// outcome against the foe).
    fn next_turn(&self, current_turn: usize, num_seats: usize) -> usize {
        let foe = 1 - current_turn;
        let hit = self.tables[current_turn]
            .last_move
            .and_then(|mv| self.tables[foe].shots[mv])
            .unwrap_or(false);

        if hit { current_turn }
        else { (current_turn + 1) % num_seats }
    }
}