//! Room bootstrap: agent teams, CPU brains and the `GameKind` facade.
//!
//! This module is where a room gets *populated* before entering the
//! hub: [`GameKind::create`] is the single funnel used by the HTTP
//! handler, wiring the right table type, seat count, agents and CPU
//! brains for the requested game.
//!
//! Seating convention used across the codebase: **seat 0 is always the
//! host**, and in `vs_cpu` rooms every seat > 0 is a CPU. Adding a
//! future "humans only after host" variant means touching only
//! [`build_agents`].

use std::{str::FromStr, sync::Arc};

use crate::games::{
    Agent, AgentKind, CpuBrain, CreatedRoom, GameError, GameHub, GameKind, GameLogic, SmartishBrain,
    battleship::BattleShipTable, connect4::Conn4Table, generate_token,
};

/// Builds the full seat roster for a new room.
///
/// Identity flow: the host's requested name/figure (or defaults) settle
/// first, then each subsequent seat defaults against the previously
/// taken values — so two CPUs never draw the same figure or default
/// name. Only the host leaves this function pre-authenticated
/// (`token` minted here); other humans receive theirs at join time.
pub fn build_agents(host_name: Option<String>, host_fig: Option<char>, vs_cpu: bool, seats: usize) -> Vec<Agent> {
    let mut taken_figs: Vec<char> = Vec::with_capacity(seats);
    let mut taken_names: Vec<String> = Vec::with_capacity(seats);
    let mut agents: Vec<Agent> = Vec::with_capacity(seats);

    for seat in 0..seats {
        let (kind, name, fig) = match seat {
            0 => (AgentKind::Human, host_name.clone(), host_fig),
            _ if vs_cpu => (AgentKind::Cpu, None, None),
            _ => (AgentKind::Human, None, None),
        };
        let agent = Agent::new(kind, name, fig, seat, &taken_figs, &taken_names);
        taken_figs.push(agent.fig);
        taken_names.push(agent.name.clone());
        agents.push(agent);
    }

    // Host is the only seat minted at creation; CPU seats stay
    // unauthenticated forever, joining humans get tokens from `claim`.
    agents[0].token = Some(generate_token());
    agents
}

/// Builds the brain column for a room: one slot per seat, `Some(brain)`
/// exactly where a CPU sits.
///
/// Currently every game's CPU is the shared heuristic
/// [`SmartishBrain`]; the generic keeps the door open for per-game
/// brains without changing the call shape.
fn build_brains<T, B, F>(vs_cpu: bool, seats: usize, make_brain: F) -> Vec<Option<Box<dyn CpuBrain<T>>>>
where
    T: GameLogic,
    B: CpuBrain<T>,
    F: Fn() -> B,
{
    if vs_cpu {
        (0..seats)
            .map(|i| match i {
                0 => None,
                _ => Some(Box::new(make_brain()) as Box<dyn CpuBrain<T>>),
            })
            .collect()
    } else {
        (0..seats).map(|_| None).collect()
    }
}

/// Generic room-creation pipeline for any [`GameLogic`].
///
/// [`GameKind::create`] delegates here per game; the function exists so
/// `GameKind` carries zero generics itself and stays a plain enum.
///
/// # Errors
///
/// Propagates [`GameError`] from [`GameHub::create_room`] (room-id
/// conflicts, capacity limits).
fn create_for<L>(hub: &Arc<GameHub>, name: Option<String>, fig: Option<char>, vs_cpu: bool) -> Result<CreatedRoom, GameError>
where
    L: GameLogic,
    SmartishBrain: CpuBrain<L>,
{
    let agents = build_agents(name, fig, vs_cpu, L::SEATS);
    let brains = build_brains::<L, _, _>(vs_cpu, L::SEATS, || SmartishBrain);
    let (room_id, host_token) = hub.create_room(agents, brains)?;
    Ok(CreatedRoom { room_id, host_token })
}

impl FromStr for GameKind {
    type Err = GameError;

    /// Parses the wire identifier of a game (`"connect4"`, `"battleship"`)
    /// as used by `POST /games/rooms` bodies.
    ///
    /// # Errors
    ///
    /// Returns [`GameError::ErrorProtocol`] for any other string; the
    /// handler surfaces it as a `400`-equivalent [`crate::handlers::structs::ApiError`].
    fn from_str(s: &str) -> Result<Self, GameError> {
        match s {
            "connect4" => Ok(Self::Connect4),
            "battleship" => Ok(Self::BattleShips),
            other => Err(GameError::ErrorProtocol(format!("jogo desconhecido: {}", other))),
        }
    }
}

impl GameKind {
    /// Creates a fully populated room of this game on the hub.
    ///
    /// The only public entry point for room creation — the HTTP handler
    /// calls it directly. Dispatches to [`create_for`] with the game's
    /// concrete table type; seat count and brain wiring derive from
    /// [`GameLogic::SEATS`] and `vs_cpu`.
    ///
    /// # Errors
    ///
    /// Propagates [`GameError`] from any stage (bad game id never
    /// reaches here — `from_str` filters it first).
    pub fn create(&self, hub: &Arc<GameHub>, host_name: Option<String>, host_fig: Option<char>, vs_cpu: bool)
        -> Result<CreatedRoom, GameError> {

        match self {
            Self::Connect4 => create_for::<Conn4Table>(hub, host_name, host_fig, vs_cpu),
            Self::BattleShips => create_for::<BattleShipTable>(hub, host_name, host_fig, vs_cpu),
        }
    }
}