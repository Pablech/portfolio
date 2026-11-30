//! The 69 four-cell windows of a 6×7 Connect Four board.
//!
//! Generated once (lazily) at first use and asserted to the exact
//! expected count — a wrong generation would silently corrupt win
//! detection, so the `assert_eq!` is a build-time-ish tripwire that
//! fires on the first game rather than letting invalid combinations
//! decide matches.
//!
//! Index math is flat over the row-major board: horizontal windows
//! stride by 1, vertical by 7, diagonals by ±8/±6 (here -6 family),
//! each anchored only at positions where the whole window stays inside
//! the board.

use std::sync::LazyLock;

/// All winning windows: 24 horizontal, 21 vertical, 24 diagonal (12 of
/// each slope). A player wins by owning all 4 cells of any window.
pub static COMBS: LazyLock<Vec<[usize; 4]>> = LazyLock::new(|| {
    let mut c = Vec::with_capacity(69);
    for v in 0..6_usize { for h in 0..4_usize {
        let p = v * 7 + h; c.push([p, p+1, p+2, p+3]); }}
    for h in 0..7_usize { for v in 0..3_usize {
        let p = v * 7 + h; c.push([p, p+7, p+14, p+21]); }}
    for v in 0..3_usize { for h in 0..4_usize {
        let p = v * 7 + h; c.push([p, p+8, p+16, p+24]); }}
    for v in 3..6_usize { for h in 0..4_usize {
        let p = v * 7 + h; c.push([p, p-6, p-12, p-18]); }}
    assert_eq!(c.len(), 69);
    c
});