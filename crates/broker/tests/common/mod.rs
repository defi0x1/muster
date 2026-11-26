//! A broker on port 0, fake workers over real WebSockets, and a tiny HTTP client.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signer, SigningKey};
use futures_util::{SinkExt, StreamExt};
use muster_broker::{Broker, Config};
use muster_proto::api::{AuditEvent, PlanTask, Snapshot};
use muster_proto::worker::{BrokerMsg, WorkerMsg};
use muster_proto::{AgentLogin, SessionId, WorkerId, WorkerScope};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message as Ws;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub const WAIT: Duration = Duration::from_secs(5);

pub struct TestBroker {
    pub broker: Broker,
    pub port: u16,
    pub cookie: String,
    pub dir: std::path::PathBuf,
}

pub async fn start() -> TestBroker {
    start_with(Config::new).await
}

/// A broker whose config is made from its data folder.
pub async fn start_with(config: impl FnOnce(std::path::PathBuf) -> Config) -> TestBroker {
    let dir = temp_dir();
    start_in(dir.clone(), config(dir)).await
}

pub fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("muster-test-{}", rand::random::<u64>()))
}

/// A broker with this config in `dir`, signed in through `/api/auth/github` and its callback.
pub async fn start_in(dir: std::path::PathBuf, config: Config) -> TestBroker {
    let mut tb = start_signed_out(dir, config).await;
    let port = tb.port;
    let (status, headers, _) = tb.http("GET", "/api/auth/github", &[], "").await;
    assert_eq!(status, 303);
    let callback = header(&headers, "location")
        .strip_prefix(&format!("http://127.0.0.1:{port}"))
        .unwrap()
        .to_string();
    let (status, headers, _) = tb.http("GET", &callback, &[], "").await;
    assert_eq!(status, 303);
    let set = headers
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
        .unwrap();
    tb.cookie = set["set-cookie:".len()..]
        .trim()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    tb
}

/// A broker with this config in `dir`, not signed in.
pub async fn start_signed_out(dir: std::path::PathBuf, config: Config) -> TestBroker {
    let broker = Broker::open(config).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let b = broker.clone();
    tokio::spawn(async move { b.serve(listener, std::future::pending()).await });
    TestBroker {
        broker,
        port,
        cookie: String::new(),
        dir,
    }
}

/// A header's value from raw header text.
pub fn header(head: &str, name: &str) -> String {
    head.lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
        .unwrap_or_default()
}

impl TestBroker {
    /// Raw HTTP/1.1. Returns status, header text and body.
    pub async fn http(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> (u16, String, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Length: {}\r\n",
            self.port,
            body.len()
        );
        if !body.is_empty() {
            req.push_str("Content-Type: application/json\r\n");
        }
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(body);
        s.write_all(req.as_bytes()).await.unwrap();
        let mut out = Vec::new();
        tokio::time::timeout(WAIT, s.read_to_end(&mut out))
            .await
            .unwrap()
            .unwrap();
        let text = String::from_utf8_lossy(&out).to_string();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, head.to_string(), body.to_string())
    }

    /// As the signed-in person, with the x-muster header.
    pub async fn person(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let cookie = self.cookie.clone();
        let (s, _, b) = self
            .http(
                method,
                path,
                &[("cookie", &cookie), ("x-muster", "1")],
                body,
            )
            .await;
        (s, b)
    }

    /// As the communicator (bearer token), with the x-muster header.
    pub async fn communicator(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let auth = format!("Bearer {}", self.broker.communicator_token());
        let (s, _, b) = self
            .http(
                method,
                path,
                &[("authorization", &auth), ("x-muster", "1")],
                body,
            )
            .await;
        (s, b)
    }

    pub async fn snapshot(&self) -> Snapshot {
        let (s, body) = self.person("GET", "/api/snapshot", "").await;
        assert_eq!(s, 200);
        serde_json::from_str(&body).unwrap()
    }

    pub async fn audit(&self) -> Vec<AuditEvent> {
        self.broker.audit().flush().await;
        self.broker.audit().after(0, 10_000)
    }

    pub async fn audited(&self, action: &str, target: &str) -> usize {
        self.audit()
            .await
            .iter()
            .filter(|e| e.action == action && e.target == target)
            .count()
    }

    /// Pair a new worker: Hello, Proof, PairPending, confirm on the website, Welcome.
    pub async fn pair(&self, name: &str) -> FakeWorker {
        let mut w =
            FakeWorker::connect(self.port, SigningKey::from_bytes(&rand::random()), name).await;
        match w.handshake().await {
            BrokerMsg::PairPending { code } => {
                let snap = self.snapshot().await;
                let p = snap.pairings.iter().find(|p| p.code == code).unwrap();
                let (s, _) = self
                    .person("POST", &format!("/api/pairings/{}/confirm", p.id), "")
                    .await;
                assert_eq!(s, 200);
            }
            other => panic!("expected PairPending, got {other:?}"),
        }
        match w.next().await {
            BrokerMsg::Welcome { worker, .. } => w.id = worker,
            other => panic!("expected Welcome, got {other:?}"),
        }
        w
    }

    /// Reconnect a known worker: it is welcomed without pairing.
    pub async fn reconnect(&self, old: FakeWorker) -> FakeWorker {
        let (key, name, id) = (old.key.clone(), old.name.clone(), old.id.clone());
        drop(old);
        let mut w = FakeWorker::connect(self.port, key, &name).await;
        match w.handshake().await {
            BrokerMsg::Welcome { worker, .. } => assert_eq!(worker, id),
            other => panic!("expected Welcome, got {other:?}"),
        }
        w.id = id;
        w
    }

    /// Propose and approve a one-task plan for this worker; the worker gets StartSession and
    /// answers SessionStarted.
    pub async fn start_session(&self, w: &mut FakeWorker, path: &str) -> SessionId {
        let plan = self
            .broker
            .propose_plan(
                "test",
                vec![PlanTask {
                    title: format!("work on {path}"),
                    goal: "do it".into(),
                    worker: w.id.clone(),
                    reason: "test".into(),
                    owned_paths: vec![path.into()],
                }],
            )
            .await
            .unwrap();
        let (s, _) = self
            .person("POST", &format!("/api/plans/{}/approve", plan.id), "")
            .await;
        assert_eq!(s, 200);
        let start = match w.next().await {
            BrokerMsg::StartSession(start) => start,
            other => panic!("expected StartSession, got {other:?}"),
        };
        assert!(start.git_url.contains("/git/"));
        w.send(&WorkerMsg::SessionStarted {
            session: start.session.clone(),
        })
        .await;
        start.session
    }
}

pub struct FakeWorker {
    pub ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    pub key: SigningKey,
    pub name: String,
    pub id: WorkerId,
}

impl FakeWorker {
    pub async fn connect(port: u16, key: SigningKey, name: &str) -> Self {
        let (ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/worker"))
            .await
            .unwrap();
        Self {
            ws,
            key,
            name: name.into(),
            id: WorkerId(String::new()),
        }
    }

    pub fn hello(&self) -> WorkerMsg {
        WorkerMsg::Hello {
            public_key: B64.encode(self.key.verifying_key().as_bytes()),
            name: self.name.clone(),
            folder: format!("/tmp/{}", self.name),
            scope: WorkerScope::Folder,
            agent_login: AgentLogin::Own,
            version: "test".into(),
        }
    }

    /// Hello, Challenge, Proof. Returns the broker's answer.
    pub async fn handshake(&mut self) -> BrokerMsg {
        self.send(&self.hello()).await;
        let nonce = match self.next().await {
            BrokerMsg::Challenge { nonce } => B64.decode(nonce).unwrap(),
            other => panic!("expected Challenge, got {other:?}"),
        };
        let signature = B64.encode(self.key.sign(&nonce).to_bytes());
        self.send(&WorkerMsg::Proof { signature }).await;
        self.next().await
    }

    pub async fn send(&mut self, m: &WorkerMsg) {
        self.send_raw(&serde_json::to_string(m).unwrap()).await;
    }

    pub async fn send_raw(&mut self, s: &str) {
        self.ws.send(Ws::Text(s.to_string().into())).await.unwrap();
    }

    pub async fn next(&mut self) -> BrokerMsg {
        self.try_next(WAIT).await.expect("no frame from the broker")
    }

    /// The next frame within `wait`, or None (also when the socket closed).
    pub async fn try_next(&mut self, wait: Duration) -> Option<BrokerMsg> {
        loop {
            match tokio::time::timeout(wait, self.ws.next()).await {
                Ok(Some(Ok(Ws::Text(t)))) => {
                    return Some(serde_json::from_str(t.as_str()).unwrap());
                }
                Ok(Some(Ok(Ws::Ping(_) | Ws::Pong(_)))) => continue,
                _ => return None,
            }
        }
    }
}

/// A browser WebSocket with our Origin and the person's cookie.
pub async fn browser_ws(
    tb: &TestBroker,
    path: &str,
    origin: &str,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>, tokio_tungstenite::tungstenite::Error> {
    let mut req = format!("ws://127.0.0.1:{}{path}", tb.port)
        .into_client_request()
        .unwrap();
    req.headers_mut().insert("origin", origin.parse().unwrap());
    req.headers_mut()
        .insert("cookie", tb.cookie.parse().unwrap());
    tokio_tungstenite::connect_async(req)
        .await
        .map(|(ws, _)| ws)
}

pub fn own_origin(tb: &TestBroker) -> String {
    format!("http://127.0.0.1:{}", tb.port)
}
