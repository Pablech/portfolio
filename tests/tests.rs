// Integration tests are not part of the published API documentation;
// the missing-docs lint stays scoped to the library.
#![allow(missing_docs)]
mod common;
mod integration {
    mod connect4;
    mod game_core;
    mod http;
    mod ws_pvp;
    mod battleship;
}