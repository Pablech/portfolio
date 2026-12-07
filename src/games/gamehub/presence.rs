//! Seat presence: identity lifecycle, chat policy and grace sweeps.
//!
//! A seat's presence lifecycle is: vacant → claimed (token minted in
//! [`GameRoom::claim_seat`]) → attached (token confirmed in
//! [`GameRoom::seat_info`]) → left (grace countdown started by
//! [`GameRoom::mark_left`]) → back to vacant, via either an expiry
//! ([`GameRoom::expire_inactive_seat`]) or an explicit quit
//! ([`GameRoom::vacate_seat`]).
//!
//! Vacancy rule: a seat is claimable when its agent is a human with no
//! token *or* whose `last_left` has aged past `seat_grace` — reconnect
//! candidates within the window are protected.
//!
//! [`GameRoom::clear_seat`] resets a seat to its recorded defaults
//! (default name/figure, no token, zeroed timers) so the next occupant
//! starts clean and defaults never leak identity between players.

use std::time::{Duration, Instant};

use crate::{games::{AgentKind, ExpiredSeat, GameError, GameLogic, GameRoom, GameState, generate_token, utils::{choice_fig, resolve_name}}, handlers::structs::ClaimedSeat};

impl <L: GameLogic> GameRoom<L> {
    /// Authenticates a token and returns join info for the seat.
    ///
    /// Also performs reconnect recovery: a seat whose grace already
    /// expired is cleared on the spot (and rejected); a live seat gets
    /// its `last_left` forgiven and its move clock armed if fresh.
    /// Chat availability is computed here (`chat` = 2+ humans), matching
    /// the frontend rule that partidas contra CPU never open chat.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorJoin`] for unknown tokens and expired sessions.
    pub(super) fn seat_info(&mut self, token: &str, req_id: Option<&str>) -> Result<GameState, GameError> {
        let Some(indx) = self.agents.iter().position(|a| a.token.as_deref() == Some(token)) else {
            return Err(GameError::ErrorJoin("token inválido para esta sala".into()));
        };

        if let Some(req) = req_id {
            if let Some(cached) = self.request_cache.get(&format!("join:{indx}:{req}")) {
                return Ok(cached.clone());
            }
        }

        if self.last_left[indx].is_some_and(|at| at.elapsed() >= self.seat_grace) {
            self.clear_seat(indx);
            return Err(GameError::ErrorJoin("sessão expirada por inatividade".into()));
        }

        self.last_left[indx] = None;
        if self.last_move[indx].is_none() {
            self.last_move[indx] = Some(Instant::now());
        }

        let humans = self.agents.iter().filter(|a| matches!(a.kind, AgentKind::Human)).count();
        let res = GameState::JoinInfo {
            joined: self.agents[indx].name.clone(),
            room_id: self.room_id.clone(),
            chat: humans >= 2,
            seat: indx,
        };

        if let Some(req) = req_id {
            self.request_cache.put(format!("join:{indx}:{req}"), res.clone());
        }
        Ok(res)
    }

    /// Claims the first claimable seat, resolving identity on arrival.
    ///
    /// Contratos aplicados: nome duplicado recebe sufixo de assento
    /// (nunca rejeição); figura em uso **rejeita** com
    /// [`GameError::ErrorValidation`] — figures are hard-unique board
    /// identifiers, names are merely display. Joining a *finished* full
    /// room resets it into a fresh match immediately (the newcomer
    /// asked to play, not to vote); joining a running full room only
    /// fires `on_table_full` bookkeeping.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorJoin`] when no seat is claimable;
    /// [`GameError::ErrorValidation`] on figure collision.
    pub(super) fn claim_seat(&mut self, name: Option<String>, fig: Option<char>) -> Result<ClaimedSeat, GameError> {
        let indx = self.agents.iter().enumerate().position(|(i, a)| {
            matches!(a.kind, AgentKind::Human) && (a.token.is_none() ||
                self.last_left[i].is_some_and(|at| at.elapsed() >= self.seat_grace))
            }).ok_or_else(|| GameError::ErrorJoin("sala cheia ou partida solo".into()))?;

        let taken_names: Vec<String> = self.agents.iter()
            .enumerate().filter(|&(i, _)| i != indx)
            .map(|(_, a)| a.name.clone()).collect();

        let default_name = self.agents[indx].default_name.clone();
        let resolved_name = resolve_name(name, &default_name, indx, &taken_names);

        let taken_figs: Vec<char> = self.agents.iter().enumerate()
            .filter(|&(i, _)| i != indx).map(|(_, a)| a.fig).collect();
        let resolved_fig = fig.unwrap_or_else(|| choice_fig(&taken_figs));

        if taken_figs.contains(&resolved_fig) {
            return Err(GameError::ErrorValidation(format!("figura {} em uso", resolved_fig)));
        }

        self.clear_seat(indx);
        let token = generate_token();
        let now = Instant::now();

        {
            let agent = &mut self.agents[indx];
            agent.token = Some(token.clone());
            agent.name = resolved_name;
            agent.fig = resolved_fig;
            self.rematch_votes[indx] = false;
            self.last_move[indx] = Some(now);
        }

        if self.finished && self.is_full() {
            self.reset();
        } else if self.is_full() {
            self.game.on_table_full();
            self.last_move[self.turn] = Some(Instant::now());
        }

        let agent = &self.agents[indx];
        Ok(ClaimedSeat { token, joined: agent.name.clone(), room_id: self.room_id.clone() })
    }

    /// Marks the seat as departed (accidental-disconnect path), starting
    /// its grace countdown without freeing it — a reconnect within the
    /// window resumes seamlessly via [`GameRoom::seat_info`].
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorJoin`] for unknown tokens.
    pub(super) fn mark_left(&mut self, token: &str) -> Result<String, GameError> {
        let indx = self.get_index(token)
            .ok_or_else(|| GameError::ErrorJoin("token inválido".into()))?;

        self.last_left[indx] = Some(Instant::now());
        Ok(self.agents[indx].name.clone())
    }

    /// Frees the seat immediately (explicit quit path): token, identity
    /// and timers reset, defaults restored, seat instantly claimable.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorJoin`] for unknown tokens.
    pub(super) fn vacate_seat(&mut self, token: &str) -> Result<String, GameError> {
        let indx = self.get_index(token)
            .ok_or_else(|| GameError::ErrorJoin("token inválido".into()))?;

        let name = self.agents[indx].name.clone();
        self.clear_seat(indx);
        Ok(name)
    }

    /// Validates a chat line under the seat's identity.
    ///
    /// Policy: non-empty, ≤ 240 chars, ≥ 500 ms between lines per seat.
    /// Validation only — the caller (WS layer) performs fan-out.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorValidation`] for each rule violation;
    /// [`GameError::ErrorJoin`] for unknown tokens.
    pub(super) fn chat_line(&mut self, token: &str, text: &str) -> Result<String, GameError> {
        let indx = self.get_index(token)
            .ok_or_else(|| GameError::ErrorJoin("token inválido".into()))?;

        let trimmed = text.trim();
        if trimmed.is_empty() {
            return  Err(GameError::ErrorValidation("mensagem vazia".into()));
        }

        if trimmed.chars().count() > 240 {
            return Err(GameError::ErrorValidation("mensagem muito longa (máximo 240 caracteres)".into()));
        }

        if let Some(Some(at)) = self.last_chat.get(indx) {
            if at.elapsed() < Duration::from_millis(500) {
                return Err(GameError::ErrorValidation(format!("rate limit de: {}", self.agents[indx].name)));
            }
        }

        self.last_chat[indx] = Some(Instant::now());
        Ok(self.agents[indx].name.clone())
    }

    /// Produces the per-seat output column of the current board.
    ///
    /// Shared-output games collapse to one string; seat-private games
    /// render one entry per seat (indexed by seat number, consumed by
    /// [`GameState::for_seat`]).
    pub(super) fn outputs(&self) -> Vec<String> {
        if self.game.shared_output() {
            vec![self.game.output(&self.agents, &None)]
        } else {
            (0..self.agents.len())
                .map(|seat| self.game.output(&self.agents, &Some(seat))).collect()
        }
    }

    /// Whether the room is fully seated: every non-CPU agent holds a
    /// token. Used to fire `on_table_full` and gate resets.
    pub(super) fn is_full(&self) -> bool {
        self.agents.iter().all(|a| matches!(a.kind, AgentKind::Cpu) || a.token.is_some())
    }

    /// Sweeps exactly one expired seat per call, priority-ordered.
    ///
    /// First checks the seat whose *turn* it is (idle-to-move), then any
    /// other seat whose leave countdown expired. Runs only on unfinished
    /// games — on finished games the rematch timeout governs instead —
    /// and never touches token-less seats (open vacancies, CPUs).
    pub(super) fn expire_inactive_seat(&mut self) -> Option<ExpiredSeat> {
        if self.seat_grace.is_zero() || self.finished {
            return None;
        }

        let seat = self.turn;
        if let Some(agent) = self.agents.get(seat) {
            if matches!(agent.kind, AgentKind::Human) && agent.token.is_some() {
                if let Some(idle_since) = self.last_move[seat] {
                    if idle_since.elapsed() >= self.seat_grace {
                        let name = agent.name.clone();
                        self.clear_seat(seat);
                        return Some(ExpiredSeat { seat, name, state: self.snapshot_state() });
                    }
                }
            }
        }

        for i in 0..self.agents.len() {
            let agent = &self.agents[i];
            if !matches!(agent.kind, AgentKind::Human) || agent.token.is_none() {
                continue;
            }
            if let Some(left_at) = self.last_left[i] {
                if left_at.elapsed() >= self.seat_grace {
                    let name = agent.name.clone();
                    self.clear_seat(i);
                    return Some(ExpiredSeat { seat: i, name, state: self.snapshot_state() });
                }
            }
        }
        None
    }

    /// Resets a seat to its defaults: token revoked, identity restored
    /// from `default_*`, all per-seat timers and votes zeroed.
    pub(super) fn clear_seat(&mut self, indx: usize) {
        let agent = &mut self.agents[indx];

        {
            agent.token = None;
            agent.name = agent.default_name.clone();
            agent.fig = agent.default_fig;
            self.last_left[indx] = None;
            self.rematch_votes[indx] = false;
            self.last_move[indx] = None;
        }
    }
}