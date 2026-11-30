//! The Battleship flavor of [`SmartishBrain`]: probability hunting with
//! target-mode pursuit.
//!
//! Two regimes, mutually exclusive:
//!
//! - **Hunt** (no unresolved hits): pick from untouched cells weighted
//!   by a density map — for every alive ship, count its legal placements
//!   covering each untouched cell — times a parity boost on cells whose
//!   `(row+col)` is a multiple of the smallest alive ship's size (a
//!   sieve guaranteeing the smallest ship is eventually findable).
//! - **Target** (≥ 1 unresolved hit): from the hit's orthogonal
//!   neighbors, score alignment continuation (+2 along any
//!   established row/column pair) and adjacency to other pending hits,
//!   tie-break by density, choose randomly among the best.
//!
//! Knowledge used: own shot outcomes, per-ship hit counts, and the
//! no-touch rule — sunk ships cast a halo of guaranteed water (see
//! [`crate::games::battleship::area_clear`]) that prunes both regimes. The brain reads the foe
//! sea *through its own shots*, never the raw ship map, so it cannot
//! cheat even by accident.

use rand::seq::SliceRandom;

use crate::games::{CpuBrain, SmartishBrain,
    battleship::{AgentSea, BattleShipTable, CELLS, FLEET, GRID, utils::ship_cells}};

/// Orthogonal offsets, grid-relative.
const ORTHO: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// Whether `c` neighbors any cell of a *sunk* ship — guaranteed water
/// under the no-touch rule.
fn sunk_halo(foe: &AgentSea, c: usize) -> bool {
    let (row, col) = (c / GRID, c % GRID);
    for dr in -1i32..=1 {
        for dc in -1i32..=1 {
            let nr = row as i32 + dr;
            let nc = col as i32 + dc;
            if !(0..GRID as i32).contains(&nr) || !(0..GRID as i32).contains(&nc) {
                continue;
            }
            let n = nr as usize * GRID + nc as usize;
            let id = foe.ships[n];
            if id != 0 && ship_sunk(foe, id) {
                return true;
            }
        }
    }
    false
}

/// Whether ship `id` accumulated its full complement of hits.
fn ship_sunk(foe: &AgentSea, id: u8) -> bool {
    let (_, size, _) = FLEET[(id - 1) as usize];
    foe.hits[(id - 1) as usize] >= size
}

/// Hit cells belonging to ships that are *not yet* sunk — the target
/// regime's seeds.
fn pending_hits(foe: &AgentSea) -> Vec<usize> {
    (0..CELLS)
        .filter(|&c| foe.shots[c] == Some(true) && !ship_sunk(foe, foe.ships[c]))
        .collect()
}

/// Placement-density map: per untouched cell, how many legal placements
/// of every alive ship cover it.
///
/// Placements are vetoed when they cross a known miss or a sunk ship's
/// halo — pruning that sharpens the map as information accumulates.
fn density(foe: &AgentSea) -> [u16; CELLS] {
    let mut map = [0u16;CELLS];
    for &(id, size, _) in &FLEET {
        if ship_sunk(foe, id) {
            continue;
        }
        for anchor in 0..CELLS {
            for vertical in [false, true] {
                let (row, col) = (anchor / GRID, anchor % GRID);
                let s = size as usize;
                if vertical && row + s > GRID { continue; }
                if !vertical && col + s > GRID { continue; }
                let cells = ship_cells(anchor, size, vertical);
                if cells.iter().any(|&c| foe.shots[c] == Some(false) || sunk_halo(foe, c)) { continue; }
                for &c in &cells {
                    if foe.shots[c].is_none() { map[c] += 1 }
                }
            }
        }
    }
    map
}

/// Whether two flat indices are orthogonally adjacent.
fn adjacent(a: usize, b: usize) -> bool {
    let (dr, dc) = (a / GRID, a % GRID);
    let (br, bc) = (b / GRID, b % GRID);
    dr.abs_diff(br) + dc.abs_diff(bc) == 1
}

/// Size of the smallest alive ship — the hunt regime's parity modulus
/// (2 minimum, meaningful even with the whole fleet sunk but the game
/// not scored).
fn min_alive_size(foe: &AgentSea) -> usize {
    FLEET.iter()
        .filter(|&&(id, _, _)| !ship_sunk(foe, id))
        .map(|&(_, size, _)| size as usize)
        .min().unwrap_or(2)
}

/// Scores the target regime's candidate cells around pending hits:
/// alignment with established pairs dominates, adjacency adds weight.
fn targets(foe: &AgentSea, pending: &[usize]) -> Vec<(usize, u32)> {
    let has_row_pair = pending.iter().enumerate()
        .any(|(i, &a)| pending[i + 1..].iter().any(|&b| a / GRID == b / GRID));
    let has_col_pair = pending.iter().enumerate()
        .any(|(i, &a)| pending[i + 1..].iter().any(|&b| a % GRID == b % GRID));

    let mut cands: Vec<(usize, u32)> = Vec::new();
    for &h in pending {
        let (row, col) = (h / GRID, h % GRID);
        for (dr, dc) in ORTHO {
            let (nr, nc) = (row as i32 + dr, col as i32 + dc);
            if !(0..GRID as i32).contains(&nr) || !(0..GRID as i32).contains(&nc) { continue; }
            let n = nr as usize * GRID + nc as usize;
            if foe.shots[n].is_some() || cands.iter().any(|&(c, _)| c == n) { continue; }
            let mut score = 1u32;
            score += pending.iter().filter(|&&p| p != h && adjacent(n, p)).count() as u32;

            if has_row_pair && n / GRID == row { score += 2; }
            if has_col_pair && n % GRID == col { score += 2; }
            cands.push((n, score));
        }
    }
    cands
}

impl CpuBrain<BattleShipTable> for SmartishBrain {
    /// Chooses per the target-then-hunt policy; see module docs.
    ///
    /// The final fallback chain is defensive only: it fires solely when
    /// every cell is already shot, which the room's game-over checks
    /// prevent from being reachable in practice.
    fn choose(&self, table: &BattleShipTable, legal: &[usize], me: u8) -> usize {
        let seat = (me - 1) as usize;
        let foe = &table[1 - seat];

        let map = density(foe);
        let pending = pending_hits(foe);

        if !pending.is_empty() {
            let cands = targets(foe, &pending);
            if let Some((best_key, _)) = cands.iter().map(|&(c, score)| ((score, map[c] as u32), c)).max_by_key(|&(k, _)| k) {
                let top: Vec<usize> = cands
                    .into_iter()
                    .filter(|&(c, score)| (score, map[c] as u32) == best_key)
                    .map(|(c, _)| c)
                    .collect();
                if let Some(&mv) = top.choose(&mut rand::thread_rng()) {
                    return mv;
                }
            }
        }

        let s_min = min_alive_size(foe);
        let pool: Vec<(usize, u32)> = (0..CELLS)
            .filter(|&c| foe.shots[c].is_none())
            .map(|c| {
                let parity = if (c / GRID + c % GRID).is_multiple_of(s_min) { 3 } else { 1 };
                (c, map[c] as u32 * parity)
            })
            .collect();

        if !pool.is_empty() {
            if let Ok(chosen) = pool.choose_weighted(&mut rand::thread_rng(), |&(_, w)| w + 1) {
                return chosen.0;
            }
        }

        legal
            .iter()
            .copied()
            .find(|&c| foe.shots[c].is_none())
            .or_else(|| legal.first().copied())
            .unwrap_or(0)
    }
}