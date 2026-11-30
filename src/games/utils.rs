//! Small identity utilities for the games backend: token generation,
//! figure picking and name-collision resolution.

use rand::prelude::IteratorRandom;

/// Pool random figures are drawn from.
///
/// Size is an upper bound on concurrent players per room supported
/// *with auto-assigned figures*; see [`choice_fig`] for the exhaustion
/// behaviour.
const RANDOM_FIGS: &[char] = &['@', '&', '%', 'C', '?', '$', '#', 'O'];

/// Generates a seat-authentication token.
///
/// UUIDv4 in simple (dash-less) form: length-stable, URL-safe and
/// unambiguous in terminal output and WS frames alike. Single-use by
/// convention — a consumed token is never re-minted, even when its seat
/// is later vacated and reclaimed.
pub fn generate_token() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Picks a random figure not present in `taken`.
///
/// # Panics
///
/// Panics when every entry of [`RANDOM_FIGS`] is taken. With the current
/// 8-figure pool this requires 8 concurrent figure-auto-assigned agents
/// in one room — impossible with today's 2-player games, but adding a
/// game with more seats (or shrinking the pool) must revisit the
/// pool-vs-seats relation.
pub fn choice_fig(taken: &[char]) -> char {
    RANDOM_FIGS
        .iter()
        .copied()
        .filter(|f| !taken.contains(f))
        .choose(&mut rand::thread_rng())
        .expect("figuras esgotadas — amplia RANDOM_FIGS")
}

/// Resolves a requested name against already-taken names.
///
/// Policy: collisions are suffixed, never rejected — a player asking for
/// a taken name keeps it plus a seat ordinal (`n` + `" {seat+1}"`), so
/// the chat and board stay unambiguous without forcing a rename.
/// `None` falls back to the caller-provided default.
pub fn resolve_name(requested: Option<String>, default_name: &str,
        seat: usize, taken_names: &[String]) -> String {
    match requested {
        Some(n) if taken_names.contains(&n) => format!("{} {}", n, seat + 1),
        Some(n) => n,
        None => default_name.to_owned(),
    }
}