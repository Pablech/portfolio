//! Agent constructors.
//!
//! Identity resolution rules shared by every constructor here:
//!
//! - **Figure**: taken from the request when given, otherwise drawn
//!   randomly from the pool of untaken figures ([`choice_fig`]).
//! - **Name**: taken verbatim when free; when it collides with an
//!   existing name, a seat-derived suffix is appended (`pablo` in two
//!   seats becomes `pablo 2` for seat 1) rather than rejecting the
//!   player; when absent, the seat default (`Player N`) applies.
//!
//! Tokens are never minted here: [`Agent::new`] leaves `token` empty and
//! the room lifecycle decides who gets authenticated (the registry
//! mints the host token; joins receive theirs from the claim).

use crate::games::{Agent, AgentKind, Human, utils::{choice_fig, resolve_name}};

impl Human {
    /// Builds a human player profile from a fully resolved identity.
    ///
    /// Unlike [`Agent::new`], no defaulting happens: both name and
    /// figure must already be validated/unique by the caller.
    pub fn new(name: String, fig: char) -> Self {
        Self { name, fig }
    }
}

impl Agent {
    /// Builds an agent with full identity resolution and defaulting.
    ///
    /// `seat` drives both the default name (`Player {seat+1}`) and the
    /// collision suffix, so the same requested name can coexist across
    /// seats. `default_name`/`default_fig` record what the agent fell
    /// back to, allowing a vacated seat to advertise its defaults to the
    /// next occupant.
    ///
    /// The returned agent carries no token — see the module docs for
    /// where authentication is minted.
    pub fn new(kind: AgentKind, name: Option<String>, fig: Option<char>, seat: usize,
            taken_figs: &[char], taken_names: &[String]) -> Self {

        let fig = fig.unwrap_or_else(|| choice_fig(taken_figs));
        let default_name = format!("Player {}", seat + 1);
        let name = resolve_name(name, &default_name, seat, taken_names);

        Self { kind, name, fig, token: None, default_name, default_fig: fig }
    }
}