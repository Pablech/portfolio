//! Gameplay core: move application, turn resolution, rematch voting.
//!
//! Two state machines meet here. The *turn machine* ([`GameRoom::apply_moves`])
//! validates auth → turn ownership → input → legality, applies the move,
//! then runs [`GameRoom::resolve_after_place`], which — after each human
//! move — applies chained CPU moves until control returns to a human
//! seat. The *rematch machine* ([`GameRoom::vote_rematch`] +
//! [`GameRoom::expire_rematch_if_due`]) opens a vote on finished games;
//! CPUs always vote yes, refusal by any human kills the vote, unanimity
//! resets the board, and the timeout ejects non-voting humans.
//!
//! `finished` interacts with the sweeps: while a game is finished the
//! seat-grace sweep stands down (`expire_inactive_seat` bails on
//! `finished`); the rematch timeout is the only janitor for lingering
//! players.

use std::time::Instant;

use crate::games::{AgentKind, ExpiredRematch, GameError, GameLogic, GameRoom, GameState, MoveOutcome, PlayResult};

impl <L: GameLogic> GameRoom<L> {
    /// Validates and applies a move, returning the resulting state.
    ///
    /// Order of checks defines the error priority for ambiguous inputs:
    /// auth → replay cache → finished game → turn → parse → legality.
    /// Auth resolves **before** the cache so a foreign `req_id` can
    /// never be looked up under another seat's namespace.
    /// Successful moves are cached under `play:{seat}:{req_id}` *after*
    /// the outcome (including CPU chaining) is fully resolved, so
    /// replays return the complete post-move state.
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] for finished games, wrong turn and
    /// illegal/unavailable moves; [`GameError::ErrorJoin`] for unknown
    /// tokens; [`GameError::ErrorValidation`] for unparseable input.
    pub(super) fn apply_moves(&mut self, token: &str, input: &str, req_id: Option<&str>) -> Result<PlayResult, GameError> {
        let agent_indx = self.get_index(token)
            .ok_or_else(|| GameError::ErrorJoin("token inválido".into()))?;

        if let Some(cached) = req_id.and_then(|req| {
            self.request_cache.get(&format!("play:{agent_indx}:{req}"))
        }) {
            return Ok(PlayResult::Replayed(cached.clone()));
        }

        if self.finished {
            return Err(GameError::ErrorMove("partida encerrada - rematch para jogar novamente".into()));
        }

        if agent_indx != self.turn {
            return Err(GameError::ErrorMove("não é seu turno".into()));
        }

        let legal = self.game.legal_moves();

        let mv: usize = L::parse_input(input)?;

        if !legal.contains(&mv) {
            return Err(GameError::ErrorMove(format!("jogada {} indisponível", L::move_label(mv))));
        }

        let player = self.turn as u8 + 1;
        self.game.place(mv, player)?;
        let outcome = self.resolve_after_place()?;

        if let Some(req) = req_id {
            self.request_cache.put(format!("play:{agent_indx}:{req}"), GameState::State(outcome.clone()));
        }

        Ok(PlayResult::Fresh(GameState::State(outcome)))
    }

    /// Casts a rematch vote and advances the rematch state machine.
    ///
    /// CPU votes are forced to `true` on every pass — they cannot hold a
    /// vote hostage. Refusal resets the vote table and reports the
    /// decliner; the declaring seat stays in the room (only timeout and
    /// explicit quit remove seats).
    ///
    /// # Errors
    ///
    /// [`GameError::ErrorMove`] when the game is still running;
    /// [`GameError::ErrorJoin`] for unknown tokens.
    pub(super) fn vote_rematch(&mut self, token: &str, accept: bool, req_id: Option<&str>) -> Result<PlayResult, GameError> {
        let agent_indx = self.get_index(token)
            .ok_or_else(|| GameError::ErrorJoin("token inválido".into()))?;

        if let Some(cached) = req_id.and_then(|req| {
            self.request_cache.get(&format!("rematch:{agent_indx}:{req}"))
        }) {
            return Ok(PlayResult::Replayed(cached.clone()));
        }

        if !self.finished {
            return Err(GameError::ErrorMove("partida em andamento".into()));
        }

        self.rematch_votes[agent_indx] = accept;

        for (a, voted) in self.agents.iter().zip(self.rematch_votes.iter_mut()) {
            if matches!(a.kind, AgentKind::Cpu) { *voted = true; }
        }

        let state = if !accept {
            self.rematch_since = None;
            self.init_rematch_votes();
            GameState::State(MoveOutcome::RematchDeclined { by: self.agents[agent_indx].name.clone(), })
        } else {
            let all_in = self.agents.iter().zip(self.rematch_votes.iter())
                .all(|(a, voted)| matches!(a.kind, AgentKind::Cpu) || *voted);
            if all_in {
                GameState::State(self.reset())
            } else {
                if self.rematch_since.is_none() {
                    self.rematch_since = Some(Instant::now());
                }
                let who = self.agents.iter().zip(self.rematch_votes.iter())
                    .find(|(a, voted)| matches!(a.kind, AgentKind::Human) && !*voted)
                    .map(|(a, _)| a.name.clone())
                    .expect("ramo pending implica humano sem voto");
                GameState::State(MoveOutcome::RematchPending { who })
            }
        };

        if let Some(req) = req_id {
            self.request_cache.put(format!("rematch:{agent_indx}:{req}"), state.clone());
        }

        Ok(PlayResult::Fresh(state))
    }

    /// Fires the rematch timeout, if it is due.
    ///
    /// Outcomes: some human never voted → that seat is cleared and
    /// reported as [`ExpiredRematch::Kicked`]; all humans voted but the
    /// reset somehow never happened, or no voting human remains →
    /// [`ExpiredRematch::Collapsed`]. Either way the vote table resets
    /// and the window closes.
    pub(super) fn expire_rematch_if_due(&mut self) -> Option<ExpiredRematch> {
        if !self.finished || self.rematch_timeout.is_zero() { return None; }

        let started = self.rematch_since?;
        if started.elapsed() < self.rematch_timeout { return None; }

        let missing = self.agents.iter().zip(self.rematch_votes.iter())
            .position(|(a, voted)| matches!(a.kind, AgentKind::Human) && !*voted && a.token.is_some());

        self.rematch_since = None;

        let Some(missing) = missing else {
            self.init_rematch_votes();
            return Some(ExpiredRematch::Collapsed { state: self.snapshot_state() });
        };

        let name = self.agents[missing].name.clone();
        self.clear_seat(missing);
        self.init_rematch_votes();

        let state = GameState::State(MoveOutcome::RematchDeclined { by: name.clone() });
        Some(ExpiredRematch::Kicked { seat: missing, name, state })
    }

    /// Current state as a synthetic `Continue` outcome, regardless of
    /// whether the game actually finished — used by sweeps and snapshots
    /// where a real outcome is not available.
    pub(super) fn snapshot_state(&self) -> GameState {
        GameState::State(MoveOutcome::Continue {
            output: self.outputs(),
            next_player: self.agents[self.turn].name.clone()
        })
    }

    /// Restores CPU-yes / human-no defaults for a fresh vote round.
    fn init_rematch_votes(&mut self) {
        for (a, voted) in self.agents.iter().zip(self.rematch_votes.iter_mut()) {
            *voted = matches!(a.kind, AgentKind::Cpu);
        }
    }

    /// Post-placement pipeline: win/draw checks and CPU chain-driving.
    ///
    /// Loop invariant: control sits at `self.turn` when the loop starts.
    /// If that seat is human, the turn is committed and the loop ends;
    /// if it is a CPU, its brain chooses, the move is applied, and the
    /// loop re-checks win/draw for the *CPU's* move too — so CPU moves
    /// can end the game exactly like human ones. The temporary
    /// `brains.take()` works around the aliasing of calling a `dyn`
    /// brain while mutating the table.
    ///
    /// # Errors
    ///
    /// Propagates [`GameError::ErrorMove`] if a CPU brain proposes an
    /// illegal move (a brain bug, surfaced loudly instead of looping).
    fn resolve_after_place(&mut self) -> Result<MoveOutcome, GameError> {
        let num_seats = self.agents.len();

        loop {
            let fig = self.turn as u8 + 1;

            if self.game.check_win(fig) {
                self.finished = true;
                return Ok(MoveOutcome::Win {
                    output: self.outputs(),
                    winner: self.agents[self.turn].name.clone(),
                });
            }

            if self.game.check_draw() {
                self.finished = true;
                return Ok(MoveOutcome::Draw {
                    output: self.outputs()
                });
            }

            self.turn = self.game.next_turn(self.turn, num_seats);
            if self.brains[self.turn].is_none() {
                self.last_move[self.turn] = Some(Instant::now());
                break;
            }

            if let Some(brain) = self.brains[self.turn].take() {
                let fig = self.turn as u8 + 1;
                let legal = self.game.legal_moves();
                let mv = brain.choose(&self.game, &legal, fig);
                self.game.place(mv, fig)?;
                self.brains[self.turn] = Some(brain);
            }
        }

        Ok(MoveOutcome::Continue {
            output: self.outputs(),
            next_player: self.agents[self.turn].name.clone(),
        })
    }

    /// Full reset to a fresh round: new board, hooks re-fired, turn back
    /// to seat 0, vote table re-initialised, replay cache flushed (old
    /// `req_id`s must not resurrect pre-reset states), clocks restarted.
    pub(super) fn reset(&mut self) -> MoveOutcome {
        self.game = L::new();
        self.game.on_host_seated();
        if self.is_full() { self.game.on_table_full(); }
        self.finished = false;
        self.turn = 0;
        self.round += 1;
        self.init_rematch_votes();
        self.request_cache.clear();
        self.last_move[self.turn] = Some(Instant::now());
        self.rematch_since = None;

        MoveOutcome::Continue {
            output: self.outputs(),
            next_player: self.agents[self.turn].name.clone(),
        }
    }
}