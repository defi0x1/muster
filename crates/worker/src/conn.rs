//! The WebSocket to the broker: Hello, Challenge, Proof, pairing, Welcome, then frames both ways.
//!
//! Reconnects for ever: the first retry is immediate, then jittered backoff capped at 8 s. Frames
//! sent while offline are kept (screen output is dropped; a snapshot redraws it) and sent after
//! the next Welcome, right after a `SessionStarted` for every running session so the broker
//! binds them to the new connection.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use muster_proto::worker::{BrokerMsg, WorkerMsg};
use muster_proto::{MAX_FRAME, SessionId, WorkerId};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout};
use tokio_tungstenite::tungstenite::Message;

use crate::identity::Identity;

/// What the tab shows about the connection.
#[derive(Debug, Clone)]
pub enum ConnEvent {
    Connecting,
    PairPending(String),
    Welcome { worker: WorkerId, name: String },
    Rejected(String),
    Disconnected(String),
}

pub struct ConnCfg {
    pub url: String,
    pub identity: Arc<Identity>,
    pub name: String,
    pub folder: String,
}

/// Sessions to re-bind after a reconnect.
pub type LiveSessions = Arc<Mutex<Vec<SessionId>>>;

const MAX_PENDING: usize = 10_000;
const PING_EVERY: Duration = Duration::from_secs(10);
const SILENCE_LIMIT: Duration = Duration::from_secs(35);

/// Delay before reconnect attempt `n` (0 = the first retry, immediate).
pub fn backoff(n: u32) -> Duration {
    if n == 0 {
        return Duration::ZERO;
    }
    let cap = 8_000u64;
    let full = (250u64 << n.min(6)).min(cap);
    let half = full / 2;
    Duration::from_millis(half + rand::random_range(0..=half))
}

fn keep(pending: &mut VecDeque<WorkerMsg>, msg: WorkerMsg) {
    // A `list_workers` call times out long before a reconnect could answer it, and a looping
    // agent must not push out the frames that matter.
    if matches!(
        msg,
        WorkerMsg::Screen { .. } | WorkerMsg::ListWorkers { .. }
    ) {
        return;
    }
    if pending.len() >= MAX_PENDING {
        pending.pop_front();
    }
    pending.push_back(msg);
}

enum End {
    /// The outbox closed: the worker is shutting down.
    Quit,
    /// The connection ended; `welcomed` says whether it got that far.
    Lost { welcomed: bool, why: String },
}

pub async fn run_connection(
    cfg: ConnCfg,
    mut outbox: mpsc::UnboundedReceiver<WorkerMsg>,
    inbox: mpsc::UnboundedSender<BrokerMsg>,
    events: mpsc::UnboundedSender<ConnEvent>,
    live: LiveSessions,
) {
    let mut pending = VecDeque::new();
    let mut failures = 0u32;
    loop {
        // Wait out the backoff, keeping what sessions send meanwhile.
        let wait = tokio::time::sleep(backoff(failures));
        tokio::pin!(wait);
        loop {
            tokio::select! {
                _ = &mut wait => break,
                m = outbox.recv() => match m {
                    Some(m) => keep(&mut pending, m),
                    None => return,
                },
            }
        }
        let _ = events.send(ConnEvent::Connecting);
        match connect_once(&cfg, &mut outbox, &inbox, &events, &live, &mut pending).await {
            End::Quit => return,
            End::Lost { welcomed, why } => {
                tracing::info!(%why, welcomed, "connection lost");
                let _ = events.send(ConnEvent::Disconnected(why));
                failures = if welcomed { 0 } else { failures + 1 };
            }
        }
    }
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn send(ws: &mut Ws, msg: &WorkerMsg) -> Result<(), String> {
    let text = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    if text.len() > MAX_FRAME {
        // Never send an oversized frame; this is a bug in whoever built it.
        tracing::warn!(len = text.len(), "dropping frame over MAX_FRAME");
        return Ok(());
    }
    ws.send(Message::Text(text.into()))
        .await
        .map_err(|e| e.to_string())
}

/// Next broker frame; `None` when the socket ends.
async fn recv(ws: &mut Ws) -> Option<Result<BrokerMsg, String>> {
    loop {
        match ws.next().await? {
            Ok(Message::Text(t)) => {
                return Some(serde_json::from_str(t.as_str()).map_err(|e| e.to_string()));
            }
            Ok(Message::Close(_)) => return None,
            Ok(_) => continue,
            Err(e) => return Some(Err(e.to_string())),
        }
    }
}

async fn connect_once(
    cfg: &ConnCfg,
    outbox: &mut mpsc::UnboundedReceiver<WorkerMsg>,
    inbox: &mpsc::UnboundedSender<BrokerMsg>,
    events: &mpsc::UnboundedSender<ConnEvent>,
    live: &LiveSessions,
    pending: &mut VecDeque<WorkerMsg>,
) -> End {
    let lost = |why: String| End::Lost {
        welcomed: false,
        why,
    };
    let mut ws = match timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async(cfg.url.as_str()),
    )
    .await
    {
        Ok(Ok((ws, _))) => ws,
        Ok(Err(e)) => return lost(format!("cannot reach the broker: {e}")),
        Err(_) => return lost("cannot reach the broker: timed out".into()),
    };
    let hello = WorkerMsg::Hello {
        public_key: cfg.identity.public_key(),
        name: cfg.name.clone(),
        folder: cfg.folder.clone(),
        scope: muster_proto::WorkerScope::Folder,
        // Broker proxy (ADR-026); the broker lends only once its vault has a token.
        agent_login: muster_proto::AgentLogin::default(),
        version: env!("CARGO_PKG_VERSION").into(),
    };
    if let Err(e) = send(&mut ws, &hello).await {
        return lost(e);
    }
    let nonce = match timeout(Duration::from_secs(10), recv(&mut ws)).await {
        Ok(Some(Ok(BrokerMsg::Challenge { nonce }))) => nonce,
        Ok(Some(Ok(BrokerMsg::Rejected { reason }))) => {
            let _ = events.send(ConnEvent::Rejected(reason.clone()));
            return lost(reason);
        }
        Ok(other) => return lost(format!("expected a challenge, got {other:?}")),
        Err(_) => return lost("no challenge from the broker".into()),
    };
    let signature = match cfg.identity.sign_nonce(&nonce) {
        Ok(s) => s,
        Err(e) => return lost(e.to_string()),
    };
    if let Err(e) = send(&mut ws, &WorkerMsg::Proof { signature }).await {
        return lost(e);
    }

    // Wait for Welcome. An unknown key waits here, as long as it takes, for the person to
    // confirm the code. Nothing may be sent before Welcome.
    loop {
        tokio::select! {
            m = recv(&mut ws) => match m {
                Some(Ok(BrokerMsg::PairPending { code })) => {
                    let _ = events.send(ConnEvent::PairPending(code));
                }
                Some(Ok(BrokerMsg::Welcome { worker, name })) => {
                    let _ = events.send(ConnEvent::Welcome { worker, name });
                    break;
                }
                Some(Ok(BrokerMsg::Rejected { reason })) => {
                    let _ = events.send(ConnEvent::Rejected(reason.clone()));
                    return lost(reason);
                }
                Some(Ok(other)) => return lost(format!("unexpected before welcome: {other:?}")),
                Some(Err(e)) => return lost(e),
                None => return lost("the broker closed the connection".into()),
            },
            m = outbox.recv() => match m {
                Some(m) => keep(pending, m),
                None => return End::Quit,
            },
        }
    }

    let gone = |why: String| End::Lost {
        welcomed: true,
        why,
    };
    let rebind: Vec<SessionId> = live.lock().map(|l| l.clone()).unwrap_or_default();
    for session in rebind {
        if let Err(e) = send(&mut ws, &WorkerMsg::SessionStarted { session }).await {
            return gone(e);
        }
    }
    while let Some(m) = pending.pop_front() {
        if let Err(e) = send(&mut ws, &m).await {
            pending.push_front(m);
            return gone(e);
        }
    }

    let mut ping = tokio::time::interval(PING_EVERY);
    let mut last_rx = Instant::now();
    loop {
        tokio::select! {
            m = ws.next() => {
                last_rx = Instant::now();
                match m {
                    Some(Ok(Message::Text(t))) => match serde_json::from_str::<BrokerMsg>(t.as_str()) {
                        Ok(msg) => { let _ = inbox.send(msg); }
                        Err(e) => tracing::warn!(%e, "bad broker frame"),
                    },
                    Some(Ok(Message::Close(_))) | None => return gone("the broker closed the connection".into()),
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return gone(e.to_string()),
                }
            }
            m = outbox.recv() => match m {
                Some(m) => {
                    if let Err(e) = send(&mut ws, &m).await {
                        keep(pending, m);
                        return gone(e);
                    }
                }
                None => {
                    let _ = ws.close(None).await;
                    return End::Quit;
                }
            },
            _ = ping.tick() => {
                if last_rx.elapsed() > SILENCE_LIMIT {
                    return gone("no answer from the broker".into());
                }
                if let Err(e) = ws.send(Message::Ping(Vec::new().into())).await {
                    return gone(e.to_string());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_is_immediate_then_capped() {
        assert_eq!(backoff(0), Duration::ZERO);
        for n in 1..40 {
            assert!(backoff(n) <= Duration::from_secs(8));
            assert!(backoff(n) > Duration::ZERO);
        }
    }

    /// While offline, a looping `list_workers` call is not kept, so it cannot push out the
    /// frames that matter.
    #[test]
    fn list_workers_is_not_kept_while_offline() {
        let s = muster_proto::SessionId("s-1".into());
        let mut pending = VecDeque::new();
        keep(
            &mut pending,
            WorkerMsg::SessionEnded {
                session: s.clone(),
                outcome: muster_proto::worker::Outcome::Done,
            },
        );
        for id in 0..(MAX_PENDING as u64 + 10) {
            keep(
                &mut pending,
                WorkerMsg::ListWorkers {
                    session: s.clone(),
                    id,
                },
            );
        }
        assert_eq!(pending.len(), 1);
        assert!(matches!(pending[0], WorkerMsg::SessionEnded { .. }));
    }
}
