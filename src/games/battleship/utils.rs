//! Placement geometry shared by board dealing and the CPU brain.
//!
//! Both functions speak flat 10×10 indices; the literals (`10`) are the
//! grid size, kept bare here so the module stays leaf-simple.

use crate::games::battleship::AgentSea;

/// Flat indices occupied by a ship of `size` anchored at `anchor`.
///
/// Horizontal ships stride by 1, vertical by 10 (one row down per
/// segment). Bounds checking is the *caller's* duty — both callers
/// (`AgentSea::random`, the brain's density map) validate fit before
/// enumerating cells.
pub fn ship_cells(anchor: usize, size: u8, vertical: bool) -> Vec<usize> {
    (0..size as usize)
        .map(|i| if vertical { anchor + i * 10 } else { anchor + i })
        .collect()
}

/// Whether `cells` can host a ship under the no-touch rule: no overlap
/// with existing ships and no orthogonal *or diagonal* adjacency to any
/// other ship (adjacency among the candidate's own cells is fine).
///
/// The rule simplifies deduction for both humans and the brain: a sunk
/// ship's halo is guaranteed water, which [`sunk_halo`-style reasoning in
/// the brain](crate::games::battleship::brain) relies on.
pub fn area_clear(sea: &AgentSea, cells: &[usize]) -> bool {
    for &c in cells {
        if sea.ships[c] != 0 { return false; }

        let (row, col) = (c / 10, c % 10);
        for dr in -1i32..=1 {
            for dc in -1i32..=1 {
                let (nr, nc) = (row as i32 + dr, col as i32 + dc);
                if !(0..10_i32).contains(&nr) || !(0..10_i32).contains(&nc) { continue; }
                let n = (nr as usize) * 10 + nc as usize;
                if sea.ships[n] != 0 && !cells.contains(&n) { return false; }
            }
        }
    }
    true
}