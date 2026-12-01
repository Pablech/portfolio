//! Terminal help texts, assembled from three embedded files.
//!
//! `default.txt` carries the shared footer (usage conventions); the
//! `site`/`game` heads carry command lists specific to each terminal
//! context. Composing at first access — instead of shipping three
//! separate strings and concatenating per request — keeps the served
//! payloads self-contained.

use std::sync::LazyLock;

/// Shared help footer embedded from `static/help/default.txt`.
const HELP_DEFAULT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/help/default.txt"));
/// Site-terminal commands, embedded from `static/help/site.txt`.
const HELP_SITE: &str    = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/help/site.txt"));
/// Games-terminal commands, embedded from `static/help/game.txt`.
const HELP_GAME: &str    = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/help/game.txt"));

/// `help_os` output: site commands + shared footer.
pub static HELP_OS_OUT: LazyLock<String> = LazyLock::new(|| { format!("{}\n{}", HELP_SITE.trim(), HELP_DEFAULT.trim_end()) });
/// `help_games` output: game commands + shared footer.
pub static HELP_GAMES_OUT: LazyLock<String> = LazyLock::new(|| { format!("{}\n{}", HELP_GAME.trim(), HELP_DEFAULT.trim_end()) });
