//! WS upgrade handler and the per-connection session pump.
//!
//! Upgrade protocol: `enter` reserves presence → token resolved →
//! `join` authenticates the seat → socket upgrades. Every early-exit
//! branch pairs its `enter` with an `exit`, including failed upgrades
//! via `on_failed_upgrade`; the successful path reclaims presence only
//! after the pump's cleanup runs. Skipping one `exit` permanently pins
//! the room against the empty-room sweep, hence the explicit pairing at
//! every return.
//!
//! Pump topology (three concurrent parts per connection):
//!
//! - **Writer task**: sole owner of the socket sink, draining two
//!   queues — the session's unicast frames and Pong payloads — then
//!   closing the sink on shutdown.
//! - **Reader loop** (`select!`): interleaves broadcast deliveries
//!   (with lag notification) and inbound frames, dispatching the latter
//!   through [`Session::dispatch`].
//! - **Room locks**: taken only inside `RoomHandle` calls; the pump
//!   itself holds no room lock, so a slow client never stalls the game.
//! - **Token binding**: `dispatch` rejects any inbound action whose
//!   token differs from the session's own authenticated token — a
//!   hijacked or buggy client can never act on another seat.
//!
//! Cleanup order at the end of `connection` is deliberate: `leave`
//! (grace countdown starts) → announce → `detach_if_same` (a fast
//! reconnect keeps its new pipe) → await the writer (drain queued
//! frames) → `exit` (releases presence).

use std::sync::Arc;
use askama_axum::IntoResponse;
use axum::{
    extract::{ws::{Message, WebSocket, WebSocketUpgrade}, Path, Query, State},
    http::StatusCode,
    response::Response,
};
use futures::{SinkExt, StreamExt};
use tokio::sync::{broadcast, mpsc};

use crate::{
    games::{
        ClientMsg, Flow, Frame, GameError, GameHub, GameState, LiveRoom, PlayResult, ServerMsg, Session, SessionParams, WsParams,
    }, state::AppState
};

/// Serializes a [`ServerMsg`]; the type's shape guarantees success.
fn ser(msg: &ServerMsg) -> String { serde_json::to_string(msg).expect("ServerMsg sempre serializa") }

/// Best-effort deserialization; protocol violations become error frames
/// downstream, never panics.
fn de<T: serde::de::DeserializeOwned>(txt: &str) -> Option<T> { serde_json::from_str(txt).ok() }

/// Handles the WS upgrade for `/games/ws/:room_id`.
///
/// Auth resolves before the socket exists: unknown room `404`, missing
/// token or rejected seat join `401`. Response codes here are plain
/// HTTP because the client has no JSON channel yet — error frames only
/// begin flowing after the upgrade completes.
pub async fn handler(State(state): State<AppState>,
    Path(room_id): Path<String>, Query(params): Query<WsParams>,
    ws: WebSocketUpgrade, ) -> Response {

    let Some(live) = state.games.enter(&room_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let Some(token) = params.token else {
        state.games.exit(&room_id, &live);
        return StatusCode::UNAUTHORIZED.into_response();
    };

    let Ok(GameState::JoinInfo { joined, chat, seat, .. }) = live.handle.join(&token, None).await else {
        state.games.exit(&room_id, &live);
        return StatusCode::UNAUTHORIZED.into_response();
    };

    let rx = live.tx.subscribe();
    let hub = state.games.clone();

    let session_params = SessionParams {
        room_id: room_id.clone(),
        token,
        seat,
        joined,
        chat,
    };

    // Failed upgrade must also undo `enter`, or presence leaks.
    ws.on_failed_upgrade({
        let hub = hub.clone();
        let live = live.clone();
        let room_id = room_id.clone();
        move |_err| hub.exit(&room_id, &live)
    }).on_upgrade(move |socket| {
        Session::connection(hub, live, session_params, rx, socket)
    })
}

impl Session {
    /// Queues one JSON frame for delivery through this seat's pipe.
    async fn send(&self, json: String) {
        let _ = self.out_tx.send(json).await;
    }

    /// Sends this seat an error frame derived from a domain error.
    async fn push_error(&self, err: &GameError) {
        let (code, err) = err.as_tuple();
        self.send(ser(&ServerMsg::Error { code, message: err.to_string() })).await;
    }

    /// Sends this seat a state frame, projecting it to the seat's view.
    async fn push_state(&self, state: GameState, req_id: Option<String>) {
        self.send(ser(&ServerMsg::State { state, req_id })).await;
    }

    /// Classifies one inbound socket event into pump vocabulary.
    ///
    /// Pings are answered via the writer task (the socket sink is owned
    /// by it); binary frames are rejected with a protocol error but do
    /// not close the session; close frames, transport errors and stream
    /// end all collapse to [`Frame::Close`].
    async fn on_frame(&self, msg: Option<Result<Message, axum::Error>>) -> Frame {
        match msg {
            Some(Ok(Message::Text(txt))) => Frame::Text(txt),
            Some(Ok(Message::Ping(p))) => {
                let _ = self.pong_tx.send(p.clone()).await;
                Frame::Skip
            }
            Some(Ok(Message::Pong(_))) => Frame::Skip,
            Some(Ok(Message::Binary(_))) => {
                self.push_error(
                    &GameError::ErrorProtocol("protocolo aceita apenas texto".into())
                ).await;
                Frame::Skip
            }
            Some(Ok(Message::Close(_)) | Err(_)) | None => Frame::Close,
        }
    }

    /// Forwards one broadcast message to this seat's pipe verbatim.
    async fn on_broadcast(&self, msg: ServerMsg) {
        self.send(ser(&msg)).await;
    }

    /// Routes one decoded client action to its handler.
    ///
    /// First, the action's token is checked against the session's own
    /// ([`Session::token`]); a mismatch sends an error frame and
    /// continues — the room is never reached with someone else's
    /// identity.
    ///
    /// Resulting [`Flow`]: only a successfully processed `Quit` closes
    /// the session — an authenticated quit is the single client-initiated
    /// termination path; failed actions deliver errors and keep going.
    async fn dispatch(&self, msg: ClientMsg) -> Flow {
        let act_token = match &msg {
            ClientMsg::Chat { token, .. }
            | ClientMsg::Join { token, .. }
            | ClientMsg::Play { token, .. }
            | ClientMsg::Rematch { token, .. }
            | ClientMsg::Quit { token, .. } => token,
        };

        if act_token != &self.token {
            self.push_error(&GameError::ErrorJoin("token inválido para esta sessão".into())).await;
            return Flow::Continue;
        }
        match msg {
            ClientMsg::Join { token, req_id } => self.on_join(&token, req_id).await,
            ClientMsg::Play { token, input, req_id } => {
                self.on_play(&token, &input, req_id).await
            }
            ClientMsg::Rematch { token, accept, req_id } => {
                self.on_rematch(&token, accept, req_id).await
            }
            ClientMsg::Chat { token, text, ..} => {
                match self.room.chat(&token, &text).await {
                    Ok(author) => {
                        { let _ = self.tx.send(ServerMsg::Chat { author, text: text.trim().to_owned() }); }
                    }
                    Err(e) => self.push_error(&e).await,
                }
                Flow::Continue
            }
            ClientMsg::Quit { token, .. } => {
                match self.room.quit(&token).await {
                    Ok(name) => {
                        let _ = self.tx.send(ServerMsg::Left { name: name.clone() });
                        self.send(ser(&ServerMsg::Quit { name })).await;
                        return Flow::Close;
                    }
                    Err(e) => self.push_error(&e).await,
                }
                Flow::Continue
            }
        }
    }

    /// Re-attach to the room with the seat's own token (session
    /// refresh); announces identity and chat availability.
    async fn on_join(&self, token: &str, req_id: Option<String>) -> Flow {
        match self.room.join(token, req_id.as_deref()).await {
            Ok(GameState::JoinInfo { joined, chat, .. }) => {
                self.send(ser(&ServerMsg::Joined { name: joined, room_id: self.room_id.clone(), chat })).await;
            }
            Ok(_) => unreachable!("join só devolve JoinInfo"),
            Err(e) => self.push_error(&e).await,
        }
        Flow::Continue
    }

    /// Applies a move: fresh results fan out room-wide (each seat gets
    /// its projected view and the actor's frame alone echoes `req_id`);
    /// replays go only to this seat.
    async fn on_play(&self, token: &str, input: &str, req_id: Option<String>,) -> Flow {
        match self.room.play(token, input, req_id.as_deref()).await {
            Ok(PlayResult::Fresh(st)) => {
                self.live.broadcast_state(&st, Some((self.seat, req_id))).await;
            }
            Ok(PlayResult::Replayed(st)) => {
                self.push_state(st.for_seat(self.seat), req_id).await;
            }
            Err(e) => self.push_error(&e).await,
        }
        Flow::Continue
    }

    /// Casts a rematch vote; identical delivery semantics to
    /// [`Session::on_play`].
    async fn on_rematch(&self, token: &str, accept: bool, req_id: Option<String>) -> Flow {
        match self.room.rematch(token, accept, req_id.as_deref()).await {
            Ok(PlayResult::Fresh(st)) => {
                self.live.broadcast_state(&st, Some((self.seat, req_id))).await;
            }
            Ok(PlayResult::Replayed(st)) => {
                self.push_state(st.for_seat(self.seat), req_id).await;
            }
            Err(e) => self.push_error(&e).await,
        }
        Flow::Continue
    }

    /// The full connection lifecycle: setup, pump, cleanup.
    ///
    /// Setup greets the room properly: the joiner receives its
    /// `Joined` + snapshot; every *other* connected seat also receives
    /// the joiner's `Joined` plus its own re-projection of the snapshot,
    /// so late joiners update everyone's boards without any poll.
    ///
    /// During the pump, broadcast lag is reported as a protocol error
    /// frame instead of silently skipping missed states.
    async fn connection(hub: Arc<GameHub>, live: Arc<LiveRoom>, session: SessionParams, mut rx: broadcast::Receiver<ServerMsg>, socket: WebSocket) {

        let SessionParams { room_id, token, seat, joined, chat } = session;
        let (mut sink, mut stream) = socket.split();

        let (out_tx, mut out_rx) = mpsc::channel::<String>(16);
        let (pong_tx, mut pong_rx) = mpsc::channel::<Vec<u8>>(4);

        let writer = tokio::spawn(async move {
            loop {
                tokio::select! {
                    Some(json) = out_rx.recv() => {
                        if sink.send(Message::Text(json)).await.is_err() { break; }
                    }
                    Some(payload) = pong_rx.recv() => {
                        if sink.send(Message::Pong(payload)).await.is_err() { break; }
                    }
                    else => break,
                }
            }
            let _ = sink.close().await;
        });

        live.attach_seat(seat, out_tx.clone());

        let _ = out_tx.send(ser(&ServerMsg::Joined { name: joined.clone(), room_id: room_id.clone(), chat })).await;

        let st = live.handle.snapshot().await;
        let _ = out_tx.send(ser(&ServerMsg::State { state: st.for_seat(seat), req_id: None })).await;

        for (other_seat, tx) in live.seat_targets(seat) {
            let _ = tx.send(ser(&ServerMsg::Joined { name: joined.clone(), room_id: room_id.clone(), chat })).await;
            let _ = tx.send(ser(&ServerMsg::State { state: st.for_seat(other_seat), req_id: None })).await;
        }

        let sess = Session {
            room: live.handle.clone(),
            tx: live.tx.clone(),
            hub, live, room_id,
            out_tx, pong_tx, seat,
            token: token.clone()
        };

        loop {
            tokio::select! {
                st = rx.recv() => {
                    match st {
                        Ok(gs) => sess.on_broadcast(gs).await,
                        Err(broadcast::error::RecvError::Lagged(n)) => {
                            sess.push_error(
                                &GameError::ErrorProtocol(format!("atrasou {} estados", n))
                            ).await;
                        }
                        Err(_) => break,
                    }
                }
                msg = stream.next() => {
                    let txt = match sess.on_frame(msg).await {
                        Frame::Text(txt) => txt,
                        Frame::Skip => continue,
                        Frame::Close => break,
                    };
                    let Some(client_msg) = de::<ClientMsg>(&txt) else {
                        sess.push_error(
                            &GameError::ErrorProtocol("mensagem inválida".into())
                        ).await;
                        continue;
                    };
                    if sess.dispatch(client_msg).await == Flow::Close { break; }
                }
            }
        }

        if let Ok(name) = sess.live.handle.leave(&token).await {
            let _ = sess.live.tx.send(ServerMsg::Left { name });
        }

        let hub = sess.hub.clone();
        let (room_id, live) = (sess.room_id.clone(), sess.live.clone());
        sess.live.detach_if_same(sess.seat, &sess.out_tx);
        drop(sess);
        let _ = writer.await;
        hub.exit(&room_id, &live);
    }
}