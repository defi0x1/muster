//! Lending a login through the broker's credential proxy (ADR-026), against a fake upstream.
//! No real Anthropic calls, no real Claude.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::HeaderMap;
use common::*;
use futures_util::StreamExt;
use muster_broker::Config;
use muster_proto::api::{PlanTask, VaultStatus};
use muster_proto::worker::{BrokerMsg, Outcome, StartSession, WorkerMsg};
use tokio::sync::Notify;

const TOKEN: &str = "sk-ant-oat01-VAULT-TOKEN-never-logged";

// ---- every tracing line of this test binary, to prove the token is never logged ----

static LOGS: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();

struct Sink(Arc<Mutex<Vec<u8>>>);
impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn capture_logs() -> Arc<Mutex<Vec<u8>>> {
    LOGS.get_or_init(|| {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let b = buf.clone();
        // The product's filter at its loudest: everything at trace, plus the quiet directives.
        let mut filter = tracing_subscriber::EnvFilter::new("trace");
        for d in muster_proto::LOG_QUIET {
            filter = filter.add_directive(d.parse().unwrap());
        }
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(move || Sink(b.clone()))
            .with_ansi(false)
            .try_init();
        buf
    })
    .clone()
}

// ---- fake upstream ----

#[derive(Clone, Default)]
struct Upstream {
    seen: Arc<Mutex<Vec<(String, HeaderMap)>>>,
    gate: Arc<Notify>,
}

/// `/v1/messages`: one SSE event, then the second after `gate` is notified.
/// `/v1/slow`: one SSE event, then nothing until the client goes away.
async fn fake_upstream() -> (String, Upstream) {
    let up = Upstream::default();
    let u = up.clone();
    let app = axum::Router::new().fallback(move |req: Request| {
        let u = u.clone();
        async move {
            let pq = req.uri().path_and_query().unwrap().to_string();
            u.seen
                .lock()
                .unwrap()
                .push((pq.clone(), req.headers().clone()));
            let gate = u.gate.clone();
            let slow = pq.starts_with("/v1/slow");
            let s = futures_util::stream::unfold(0u8, move |n| {
                let gate = gate.clone();
                async move {
                    match n {
                        0 => Some((
                            Ok::<_, std::io::Error>("event: message_start\ndata: {\"n\":1}\n\n"),
                            1,
                        )),
                        1 if slow => {
                            std::future::pending::<()>().await;
                            None
                        }
                        1 => {
                            gate.notified().await;
                            Some((Ok("event: message_stop\ndata: {\"n\":2}\n\n"), 2))
                        }
                        _ => None,
                    }
                }
            });
            axum::response::Response::builder()
                .header("content-type", "text/event-stream")
                .header("anthropic-ratelimit-unified-status", "allowed")
                .body(Body::from_stream(s))
                .unwrap()
        }
    });
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    tokio::spawn(async move { axum::serve(l, app).await });
    (url, up)
}

async fn broker_with(upstream: &str) -> TestBroker {
    let up = upstream.to_string();
    start_with(move |dir| {
        let mut c = Config::new(dir);
        c.lease_upstream = up;
        c
    })
    .await
}

/// The fake worker says it uses its own login; switch it to the default, the broker proxy.
async fn lend_through_proxy(tb: &TestBroker, w: &FakeWorker) {
    let (s, body) = tb
        .person(
            "PUT",
            &format!("/api/workers/{}/settings", w.id),
            r#"{"role":null,"context":null,"agent_login":"broker_proxy"}"#,
        )
        .await;
    assert_eq!(s, 200, "{body}");
}

async fn store_token(tb: &TestBroker) -> VaultStatus {
    let (s, body) = tb
        .person(
            "PUT",
            "/api/vault/claude",
            &format!(r#"{{"token":"{TOKEN}"}}"#),
        )
        .await;
    assert_eq!(s, 200, "{body}");
    assert!(!body.contains(TOKEN));
    serde_json::from_str(&body).unwrap()
}

/// Approve a one-task plan for `w` and return the StartSession it gets.
async fn begin(tb: &TestBroker, w: &mut FakeWorker, path: &str) -> StartSession {
    let plan = tb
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
    let (s, _) = tb
        .person("POST", &format!("/api/plans/{}/approve", plan.id), "")
        .await;
    assert_eq!(s, 200);
    let start = loop {
        match w.next().await {
            BrokerMsg::StartSession(start) => break start,
            _ => continue,
        }
    };
    w.send(&WorkerMsg::SessionStarted {
        session: start.session.clone(),
    })
    .await;
    start
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().build().unwrap()
}

async fn post(url: &str, bearer: &str) -> reqwest::Response {
    client()
        .post(url)
        .bearer_auth(bearer)
        .header("anthropic-beta", "fine-grained-tool-streaming-2025-05-14")
        .header("anthropic-version", "2023-06-01")
        .body(r#"{"model":"claude-haiku","messages":[]}"#)
        .send()
        .await
        .unwrap()
}

async fn eventually_403(url: &str, bearer: &str) {
    let deadline = tokio::time::Instant::now() + WAIT;
    loop {
        let r = post(url, bearer).await;
        if r.status() == 403 {
            let body: serde_json::Value = r.json().await.unwrap();
            assert_eq!(body["type"], "error");
            assert_eq!(body["error"]["type"], "permission_error");
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "still {}",
            r.status()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn proxy_swaps_the_bearer_streams_and_revokes_on_session_end() {
    let logs = capture_logs();
    let (up_url, up) = fake_upstream().await;
    let tb = broker_with(&up_url).await;
    let mut w = tb.pair("lender").await;
    lend_through_proxy(&tb, &w).await;

    // Stage 1: no token in the vault, no lease.
    let (s, body) = tb.person("GET", "/api/vault", "").await;
    assert_eq!(s, 200);
    let st: VaultStatus = serde_json::from_str(&body).unwrap();
    assert!(!st.present);
    let first = begin(&tb, &mut w, "a/").await;
    assert_eq!((first.lease.clone(), first.lease_env.clone()), (None, None));
    w.send(&WorkerMsg::SessionEnded {
        session: first.session.clone(),
        outcome: Outcome::Failed,
    })
    .await;

    // Stage 2: the owner pastes the setup-token.
    let st = store_token(&tb).await;
    assert!(st.present && !st.sign_in_again);
    assert_eq!(st.days_left, Some(365));
    let (_, body) = tb.person("GET", "/api/vault", "").await;
    assert!(!body.contains(TOKEN) && body.contains(r#""present":true"#));

    let start2 = begin(&tb, &mut w, "b/").await;
    assert!(start2.lease_env.is_none());
    let lease = start2.lease.clone().unwrap();
    assert_eq!(
        lease.base_url,
        format!("http://127.0.0.1:{}/lease/anthropic", tb.port)
    );
    let bearer = lease.bearer.0.clone();
    assert!(!bearer.contains(TOKEN));
    let url = format!("{}/v1/messages?beta=true", lease.base_url);

    // The bearer is swapped for the vault token, the beta is merged, SSE streams chunk by chunk.
    let r = post(&url, &bearer).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "text/event-stream");
    assert_eq!(r.headers()["anthropic-ratelimit-unified-status"], "allowed");
    let mut body = r.bytes_stream();
    let c1 = tokio::time::timeout(WAIT, body.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(String::from_utf8_lossy(&c1).contains("message_start"));
    up.gate.notify_one(); // The second event is only sent now: the first came through on its own.
    let mut rest = Vec::new();
    while let Some(c) = tokio::time::timeout(WAIT, body.next()).await.unwrap() {
        rest.extend_from_slice(&c.unwrap());
    }
    assert!(String::from_utf8_lossy(&rest).contains("message_stop"));
    {
        let seen = up.seen.lock().unwrap();
        let (pq, h) = seen.last().unwrap();
        assert_eq!(pq, "/v1/messages?beta=true");
        assert_eq!(h["authorization"], format!("Bearer {TOKEN}"));
        assert_eq!(
            h["anthropic-beta"],
            "fine-grained-tool-streaming-2025-05-14,oauth-2025-04-20"
        );
        assert_eq!(h["anthropic-version"], "2023-06-01");
        assert!(h.get("x-api-key").is_none());
        assert!(!format!("{h:?}").contains(&bearer));
    }

    // Unknown bearer and browser origins: 403, never 401, and the upstream is not called.
    let calls = up.seen.lock().unwrap().len();
    eventually_403(&url, "muster-lease-unknown").await;
    let r = client()
        .post(&url)
        .bearer_auth(&bearer)
        .header("origin", "http://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(up.seen.lock().unwrap().len(), calls);

    // A stream open when the session ends is cut, and the next request gets 403.
    let slow = post(&format!("{}/v1/slow", lease.base_url), &bearer).await;
    assert_eq!(slow.status(), 200);
    let mut slow = slow.bytes_stream();
    tokio::time::timeout(WAIT, slow.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    w.send(&WorkerMsg::SessionEnded {
        session: start2.session.clone(),
        outcome: Outcome::Done,
    })
    .await;
    let cut = tokio::time::timeout(WAIT, slow.next()).await.unwrap();
    assert!(matches!(cut, None | Some(Err(_))), "{cut:?}");
    eventually_403(&url, &bearer).await;

    // Audited without the token or the bearer.
    assert_eq!(tb.audited("lease.issue", &start2.session.0).await, 1);
    assert_eq!(tb.audited("lease.revoke", &start2.session.0).await, 1);
    assert_eq!(tb.audited("lease.issue", &first.session.0).await, 0);
    assert_eq!(tb.audited("vault.store", "claude").await, 1);
    let audit = serde_json::to_string(&tb.audit().await).unwrap();
    let file = std::fs::read_to_string(tb.dir.join("audit.log")).unwrap();
    let vault = std::fs::read_to_string(tb.dir.join("vault.json")).unwrap();
    for text in [&audit, &file, &vault] {
        assert!(!text.contains(TOKEN));
        assert!(!text.contains(&bearer));
    }
    let logged = String::from_utf8_lossy(&logs.lock().unwrap()).to_string();
    assert!(!logged.is_empty());
    for l in logged
        .lines()
        .filter(|l| l.contains(TOKEN) || l.contains(&bearer))
    {
        eprintln!("LEAK: {}", &l[..l.len().min(400)]);
    }
    assert!(!logged.contains(TOKEN), "token in the logs");
    assert!(!logged.contains(&bearer), "bearer in the logs");
}

#[tokio::test]
async fn task_stop_revokes_and_in_flight_requests_are_bounded() {
    let logs = capture_logs();
    let (up_url, _up) = fake_upstream().await;
    let tb = broker_with(&up_url).await;
    let mut w = tb.pair("bounded").await;
    lend_through_proxy(&tb, &w).await;
    store_token(&tb).await;
    let s = begin(&tb, &mut w, "c/").await;
    let lease = s.lease.unwrap();
    let bearer = lease.bearer.0.clone();
    let slow_url = format!("{}/v1/slow", lease.base_url);
    let mut open = Vec::new();
    for _ in 0..8 {
        let r = post(&slow_url, &bearer).await;
        assert_eq!(r.status(), 200);
        open.push(r);
    }
    assert_eq!(post(&slow_url, &bearer).await.status(), 429);
    drop(open);

    let (st, _) = tb
        .person("POST", &format!("/api/tasks/{}/stop", s.task), "")
        .await;
    assert_eq!(st, 200);
    eventually_403(&format!("{}/v1/messages", lease.base_url), &bearer).await;
    assert_eq!(tb.audited("lease.revoke", &s.session.0).await, 1);
    let logged = String::from_utf8_lossy(&logs.lock().unwrap()).to_string();
    assert!(!logged.contains(TOKEN) && !logged.contains(&bearer));
}

#[tokio::test]
async fn broker_env_sends_the_token_for_the_environment() {
    let (up_url, _up) = fake_upstream().await;
    let tb = broker_with(&up_url).await;
    let mut w = tb.pair("env").await;
    store_token(&tb).await;
    let (s, body) = tb
        .person(
            "PUT",
            &format!("/api/workers/{}/settings", w.id),
            r#"{"role":null,"context":null,"agent_login":"broker_env"}"#,
        )
        .await;
    assert_eq!(s, 200, "{body}");
    let st = begin(&tb, &mut w, "d/").await;
    assert!(st.lease.is_none());
    assert_eq!(st.lease_env.unwrap().0, TOKEN);
    // Own login: nothing lent even with a token in the vault.
    tb.person(
        "PUT",
        &format!("/api/workers/{}/settings", w.id),
        r#"{"role":null,"context":null,"agent_login":"own"}"#,
    )
    .await;
    let st = begin(&tb, &mut w, "e/").await;
    assert_eq!((st.lease, st.lease_env), (None, None));
}

#[tokio::test]
async fn vault_routes_are_for_the_person_only() {
    let tb = start().await;
    let put = format!(r#"{{"token":"{TOKEN}"}}"#);
    assert_eq!(tb.communicator("GET", "/api/vault", "").await.0, 403);
    assert_eq!(
        tb.communicator("PUT", "/api/vault/claude", &put).await.0,
        403
    );
    // No x-muster header: refused before anything else.
    let cookie = tb.cookie.clone();
    let (s, _, _) = tb
        .http("PUT", "/api/vault/claude", &[("cookie", &cookie)], &put)
        .await;
    assert_eq!(s, 403);
    // Signed out.
    let (s, _, _) = tb.http("GET", "/api/vault", &[], "").await;
    assert_eq!(s, 401);
    let (s, _) = tb.person("GET", "/api/vault", "").await;
    assert_eq!(s, 200);
    assert_eq!(
        tb.person("PUT", "/api/vault/claude", r#"{"token":"a b"}"#)
            .await
            .0,
        400
    );
    // A token ending within a week: Needs you, Sign in again.
    let soon = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
        + 3 * 24 * 3600 * 1000;
    let (s, body) = tb
        .person(
            "PUT",
            "/api/vault/claude",
            &format!(r#"{{"token":"{TOKEN}","expires_ms":{soon}}}"#),
        )
        .await;
    assert_eq!(s, 200);
    let st: VaultStatus = serde_json::from_str(&body).unwrap();
    assert!(st.sign_in_again);
    // Same millisecond: 3, a moment later: 2.
    assert!(matches!(st.days_left, Some(2 | 3)), "{st:?}");
    assert!(!body.contains(TOKEN));
}
