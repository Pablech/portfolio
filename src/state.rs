//! Shared application state passed to every Axum handler.
//!
//! [`AppState`] is deliberately a flat bag of `Arc`s; narrow extracts are
//! provided via [`FromRef`] so handlers declare exactly the dependency
//! they need (e.g. `State<Arc<GameHub>>`) instead of the whole bundle.

use std::sync::Arc;
use axum::extract::FromRef;

use crate::{core::env::EnvSetting, games::GameHub, repositories::github::client::GitHub};

/// State shared across all handlers of the router.
///
/// Each field is cheaply clonable — cloning [`AppState`] clones `Arc`
/// handles, never the underlying clients or game hub.
#[derive(Clone)]
pub struct AppState {
    /// Outbound GitHub client, used by live content handlers.
    pub gh: Arc<GitHub>,
    /// Loaded environment configuration (host, port, timings, secrets).
    pub env: Arc<EnvSetting>,
    /// Live game rooms and their lifecycle watchdogs.
    pub games: Arc<GameHub>,
}

impl FromRef<AppState> for Arc<GitHub> {
    /// Extracts the GitHub client from the full state bundle.
    fn from_ref(state: &AppState) -> Arc<GitHub> {
        state.gh.clone()
    }
}

impl FromRef<AppState> for Arc<EnvSetting> {
    /// Extracts the environment settings from the full state bundle.
    fn from_ref(state: &AppState) -> Arc<EnvSetting> {
        state.env.clone()
    }
}

impl FromRef<AppState> for Arc<GameHub> {
    /// Extracts the game hub from the full state bundle.
    fn from_ref(state: &AppState) -> Arc<GameHub> {
        state.games.clone()
    }
}