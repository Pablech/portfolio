use std::sync::LazyLock;

const HELP_DEFAULT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/help/default.txt"));
const HELP_SITE: &str    = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/help/site.txt"));
const HELP_GAME: &str    = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/help/game.txt"));

pub static HELP_OS_OUT: LazyLock<String> = LazyLock::new(|| { format!("{}{}", HELP_SITE.trim(), HELP_DEFAULT.trim_end()) });
pub static HELP_GAMES_OUT: LazyLock<String> = LazyLock::new(|| { format!("{}{}", HELP_GAME.trim(), HELP_DEFAULT.trim_end()) });
