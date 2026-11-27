//! Worker registry and pairing on WS `/worker` (F-1, R-01).
//!
//! Hello -> Challenge -> Proof (ed25519 over the nonce). A known key gets Welcome. An unknown key
//! gets PairPending with a code from the nonce and the key; nothing is trusted until the person
//! confirms it on the website. The worker id is then bound to this connection.

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message as WsMsg, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, VerifyingKey};
use futures_util::{SinkExt, StreamExt};
use muster_proto::api::{Live, Pairing, TaskStatus, Worker, WorkerState};
use muster_proto::worker::{BrokerMsg, WorkerMsg};
use muster_proto::{MAX_FRAME, WorkerId};
use tokio::sync::{mpsc, oneshot};

use crate::state::{Conn, Pending, WorkerRec};
use crate::{Broker, db, new_id, now_ms};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);
/// While a pairing waits: ping this often, and give up after this long without a frame.
const PAIRING_PING: Duration = Duration::from_secs(10);
const PAIRING_SILENCE: Duration = Duration::from_secs(30);
/// Frames waiting to go to one worker.
const WORKER_QUEUE: usize = 256;

pub async fn worker_ws(
    State(b): State<Broker>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    // A worker sends no Origin; a browser always does, and must be our own page.
    if headers.contains_key("origin") && !b.own_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_upgrade(move |socket| async move { b.run_worker(socket).await })
}

/// The pairing code: first 6 digits of a hash of the challenge nonce and the public key.
pub fn pairing_code(nonce: &[u8], public_key: &[u8]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(nonce);
    h.update(public_key);
    let bytes = h.finalize();
    let mut n = [0u8; 8];
    n.copy_from_slice(&bytes.as_bytes()[..8]);
    let n = u64::from_be_bytes(n) % 1_000_000;
    format!("{:03}-{:03}", n / 1000, n % 1000)
}

/// Short key fingerprint shown when pairing.
pub fn fingerprint(public_key: &[u8]) -> String {
    let hex = blake3::hash(public_key).to_hex();
    hex.as_bytes()[..16]
        .chunks(4)
        .filter_map(|c| std::str::from_utf8(c).ok())
        .collect::<Vec<_>>()
        .join(":")
}

async fn recv_frame(ws: &mut WebSocket) -> Option<WorkerMsg> {
    loop {
        match tokio::time::timeout(HANDSHAKE_TIMEOUT, ws.recv()).await {
            Ok(Some(Ok(WsMsg::Text(t)))) => return serde_json::from_str(t.as_str()).ok(),
            Ok(Some(Ok(WsMsg::Ping(_) | WsMsg::Pong(_)))) => continue,
            _ => return None,
        }
    }
}

async fn send_frame(ws: &mut WebSocket, msg: &BrokerMsg) -> bool {
    match serde_json::to_string(msg) {
        Ok(s) => ws.send(WsMsg::Text(s.into())).await.is_ok(),
        Err(_) => false,
    }
}

impl Broker {
    async fn run_worker(self, mut ws: WebSocket) {
        let Some(worker) = self.handshake(&mut ws).await else {
            let _ = ws.close().await;
            return;
        };
        let (tx, mut rx) = mpsc::channel::<BrokerMsg>(WORKER_QUEUE);
        let (conn, welcome) = self.bind_connection(&worker, tx.clone()).await;
        let (mut sink, mut stream) = ws.split();
        let writer = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                let Ok(s) = serde_json::to_string(&msg) else {
                    continue;
                };
                if sink.send(WsMsg::Text(s.into())).await.is_err() {
                    break;
                }
            }
            let _ = sink.close().await;
        });
        if tx.send(welcome).await.is_ok() {
            drop(tx);
            self.start_queued().await;
            while let Some(Ok(frame)) = stream.next().await {
                match frame {
                    WsMsg::Text(t) => match serde_json::from_str::<WorkerMsg>(t.as_str()) {
                        Ok(msg) => self.handle_frame(&worker, conn, msg).await,
                        Err(_) => {
                            self.record(&worker.0, "frame.invalid", &worker.0, "kept", None)
                                .await
                        }
                    },
                    WsMsg::Close(_) => break,
                    _ => {}
                }
            }
        }
        writer.abort();
        self.unbind_connection(&worker, conn).await;
    }

    /// Hello, Challenge, Proof, and pairing for an unknown key. Returns the trusted worker id.
    async fn handshake(&self, ws: &mut WebSocket) -> Option<WorkerId> {
        let Some(WorkerMsg::Hello {
            public_key,
            name,
            folder,
            scope,
            agent_login,
            ..
        }) = recv_frame(ws).await
        else {
            return None;
        };
        let nonce: [u8; 32] = rand::random();
        if !send_frame(
            ws,
            &BrokerMsg::Challenge {
                nonce: B64.encode(nonce),
            },
        )
        .await
        {
            return None;
        }
        let Some(WorkerMsg::Proof { signature }) = recv_frame(ws).await else {
            return None;
        };
        let key_bytes = B64.decode(&public_key).ok()?;
        let fp = fingerprint(&key_bytes);
        if !proof_ok(&key_bytes, &nonce, &signature) {
            self.record("unknown", "pair.rejected", &fp, "kept", Some("signature"))
                .await;
            send_frame(
                ws,
                &BrokerMsg::Rejected {
                    reason: "The signature does not match the key.".into(),
                },
            )
            .await;
            return None;
        }

        let known = self.state().worker_by_key(&public_key);
        if let Some(id) = known {
            return Some(id);
        }

        // Unknown key: list a pairing and wait for the person.
        let id = new_id("p");
        let code = pairing_code(&nonce, &key_bytes);
        let pairing = Pairing {
            id: id.clone(),
            name: name.clone(),
            folder: folder.clone(),
            code: code.clone(),
            fingerprint: fp.clone(),
        };
        let rec = WorkerRec {
            worker: Worker {
                id: WorkerId(String::new()),
                name,
                folder,
                scope,
                state: WorkerState::Offline,
                agent_login,
                role: None,
                context: None,
                fingerprint: fp.clone(),
                last_seen_ms: now_ms(),
            },
            public_key,
        };
        let (reply_tx, reply_rx) = oneshot::channel();
        self.state().pairings.insert(
            id.clone(),
            Pending {
                pairing: pairing.clone(),
                rec,
                reply: reply_tx,
            },
        );
        // However this wait ends (closed socket, silence, a dropped task), the pairing goes.
        let _guard = PairingGuard {
            broker: self.clone(),
            id: id.clone(),
        };
        self.live(Live::Pairing(pairing));
        self.record("unknown", "pair.pending", &fp, "kept", None)
            .await;
        if !send_frame(ws, &BrokerMsg::PairPending { code }).await {
            return None;
        }

        // Anything but a ping or pong before Welcome ends the connection. Pings find a worker
        // that went away without closing its socket.
        let mut reply_rx = reply_rx;
        let mut ping = tokio::time::interval(PAIRING_PING);
        let mut last_rx = tokio::time::Instant::now();
        let answer = loop {
            tokio::select! {
                r = &mut reply_rx => break r.ok().flatten(),
                m = ws.recv() => match m {
                    Some(Ok(WsMsg::Ping(_) | WsMsg::Pong(_))) => last_rx = tokio::time::Instant::now(),
                    _ => break None,
                },
                _ = ping.tick() => {
                    if last_rx.elapsed() > PAIRING_SILENCE
                        || ws.send(WsMsg::Ping(Vec::new().into())).await.is_err()
                    {
                        break None;
                    }
                }
            }
        };
        match answer {
            Some(worker) => Some(worker),
            None => {
                send_frame(
                    ws,
                    &BrokerMsg::Rejected {
                        reason: "Pairing was not confirmed.".into(),
                    },
                )
                .await;
                None
            }
        }
    }

    /// The person rejects a pairing code. Returns false if there is no such pairing.
    pub(crate) async fn reject_pairing(&self, id: &str) -> bool {
        let Some(p) = self.state().pairings.remove(id) else {
            return false;
        };
        self.live(Live::PairingGone { id: id.into() });
        self.record("You", "pair.reject", &p.pairing.fingerprint, "kept", None)
            .await;
        let _ = p.reply.send(None);
        true
    }

    /// The person confirms a pairing code: the key is stored and trusted from now on.
    pub(crate) async fn confirm_pairing(&self, id: &str) -> Option<Worker> {
        let p = self.state().pairings.remove(id)?;
        self.live(Live::PairingGone { id: id.into() });
        let mut rec = p.rec;
        let wid = {
            let mut st = self.state();
            let wid = loop {
                let id = WorkerId(new_id("w"));
                if !st.workers.contains_key(&id) {
                    break id;
                }
            };
            // Names are unique and never look like an id, so `resolve` cannot be shadowed.
            rec.worker.name = st.unique_worker_name(&rec.worker.name);
            rec.worker.id = wid.clone();
            st.workers.insert(wid.clone(), rec.clone());
            wid
        };
        self.save(db::WORKER, &wid.0, &rec).await;
        self.live(Live::Worker(rec.worker.clone()));
        self.record("You", "pair.confirm", &wid.0, "kept", None)
            .await;
        let _ = p.reply.send(Some(wid));
        Some(rec.worker)
    }

    /// Bind the worker to this connection. A newer connection replaces an older one, whose
    /// sessions stay unbound until a SessionStarted re-binds them.
    async fn bind_connection(
        &self,
        worker: &WorkerId,
        tx: mpsc::Sender<BrokerMsg>,
    ) -> (u64, BrokerMsg) {
        let (conn, rec) = {
            let mut st = self.state();
            let conn = st.next_conn_id();
            st.conns.insert(worker.clone(), Conn { id: conn, tx });
            for s in st.sessions.values_mut() {
                if &s.info.worker == worker {
                    s.conn = None;
                }
            }
            let rec = st.workers.get_mut(worker).map(|r| {
                r.worker.state = WorkerState::Ready;
                r.worker.last_seen_ms = now_ms();
                r.clone()
            });
            (conn, rec)
        };
        let name = rec
            .as_ref()
            .map(|r| r.worker.name.clone())
            .unwrap_or_default();
        if let Some(rec) = rec {
            self.save(db::WORKER, &worker.0, &rec).await;
            self.live(Live::Worker(rec.worker));
        }
        self.record(&worker.0, "worker.connect", &worker.0, "kept", None)
            .await;
        (
            conn,
            BrokerMsg::Welcome {
                worker: worker.clone(),
                name,
            },
        )
    }

    async fn unbind_connection(&self, worker: &WorkerId, conn: u64) {
        let (rec, tasks) = {
            let mut st = self.state();
            if st.conns.get(worker).map(|c| c.id) != Some(conn) {
                return; // A newer connection already replaced this one.
            }
            st.conns.remove(worker);
            for s in st.sessions.values_mut() {
                if s.conn == Some(conn) {
                    s.conn = None;
                }
            }
            // R-07: the worker's tasks pause; nothing is reported as failed.
            let mut tasks = Vec::new();
            for t in st.tasks.values_mut() {
                if t.worker.as_ref() == Some(worker)
                    && matches!(t.status, TaskStatus::Working | TaskStatus::NeedsYou)
                {
                    t.status = TaskStatus::Paused;
                    tasks.push(t.clone());
                }
            }
            let rec = st.workers.get_mut(worker).map(|r| {
                r.worker.state = WorkerState::Offline;
                r.worker.last_seen_ms = now_ms();
                r.clone()
            });
            (rec, tasks)
        };
        for t in tasks {
            self.save(db::TASK, &t.id.0, &t).await;
            self.live(Live::Task(t));
        }
        if let Some(rec) = rec {
            self.save(db::WORKER, &worker.0, &rec).await;
            self.live(Live::Worker(rec.worker));
        }
        self.record(&worker.0, "worker.disconnect", &worker.0, "kept", None)
            .await;
        self.revoke_if_gone(worker);
    }
}

/// Removes a pending pairing (and tells the website) when its connection's handshake ends.
/// Confirm and reject remove it first, so then this does nothing.
struct PairingGuard {
    broker: Broker,
    id: String,
}

impl Drop for PairingGuard {
    fn drop(&mut self) {
        if self.broker.state().pairings.remove(&self.id).is_some() {
            self.broker.live(Live::PairingGone {
                id: self.id.clone(),
            });
        }
    }
}

fn proof_ok(key: &[u8], nonce: &[u8], signature: &str) -> bool {
    let Ok(key) = <[u8; 32]>::try_from(key) else {
        return false;
    };
    let Ok(key) = VerifyingKey::from_bytes(&key) else {
        return false;
    };
    let Some(sig) = B64
        .decode(signature)
        .ok()
        .and_then(|s| Signature::from_slice(&s).ok())
    else {
        return false;
    };
    key.verify_strict(nonce, &sig).is_ok()
}
