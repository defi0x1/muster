//! Leases (ADR-026, `docs/product/adr/026-lease-through-broker-proxy.md`): a per-session bearer for the
//! credential proxy the broker hosts at `/lease/anthropic/*`.
//!
//! The agent gets `ANTHROPIC_BASE_URL` pointing here and a random bearer bound to its session,
//! task and worker. The proxy swaps that bearer for the vault's token, adds the OAuth beta header
//! and streams the answer back unchanged. The token never leaves the broker. An unknown or revoked
//! bearer gets 403, never 401: Claude Code retries a 401 for about three minutes (SP-1).
//! A lease is revoked when its session ends, its task stops or ends, or its worker is gone for good.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use muster_proto::worker::{Lease, Secret};
use muster_proto::{SessionId, TaskId, WorkerId};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};

use crate::{Broker, now_ms, random_hex};

/// Where the proxy is mounted on the broker's listener.
pub const PREFIX: &str = "/lease/anthropic";
/// Default upstream for the proxy.
pub const ANTHROPIC: &str = "https://api.anthropic.com";
const OAUTH_BETA: &str = "oauth-2025-04-20";
/// Requests one lease may have in flight at once.
pub const MAX_IN_FLIGHT: usize = 8;
/// Largest request body passed through (images in a prompt can be large).
const MAX_BODY: usize = 64 << 20;
/// How long a disconnected worker's leases live, for it to come back.
pub const WORKER_GRACE: Duration = Duration::from_secs(60);

/// Headers never passed on: hop-by-hop, the caller's credentials, and the beta list we rebuild.
const DROP_REQUEST: &[&str] = &[
    "host",
    "authorization",
    "x-api-key",
    "proxy-authorization",
    "content-length",
    "connection",
    "keep-alive",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "cookie",
    "anthropic-beta",
];
const DROP_RESPONSE: &[&str] = &[
    "connection",
    "keep-alive",
    "content-length",
    "transfer-encoding",
    "trailer",
    "upgrade",
];

struct Rec {
    session: SessionId,
    task: TaskId,
    worker: WorkerId,
    permits: Arc<Semaphore>,
    revoked: watch::Sender<bool>,
}

/// Live leases, keyed by a hash of the bearer (the bearer itself is not kept).
pub(crate) struct Leases {
    live: Mutex<HashMap<[u8; 32], Arc<Rec>>>,
    client: reqwest::Client,
    upstream: String,
}

/// Which leases to revoke.
pub(crate) enum Which<'a> {
    Session(&'a SessionId),
    Task(&'a TaskId),
    Worker(&'a WorkerId),
}

impl Leases {
    pub(crate) fn new(upstream: String) -> Self {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        Self {
            live: Mutex::new(HashMap::new()),
            client,
            upstream: upstream.trim_end_matches('/').to_string(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<[u8; 32], Arc<Rec>>> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A new bearer for this session. Never blocks; safe under the state lock.
    pub(crate) fn issue(&self, session: &SessionId, task: &TaskId, worker: &WorkerId) -> Secret {
        let bearer = format!("muster-lease-{}", random_hex(32));
        let (revoked, _) = watch::channel(false);
        self.lock().insert(
            key(&bearer),
            Arc::new(Rec {
                session: session.clone(),
                task: task.clone(),
                worker: worker.clone(),
                permits: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
                revoked,
            }),
        );
        Secret(bearer)
    }

    /// Revoke matching leases: later requests get 403 and open streams are cut.
    /// Returns the sessions whose lease ended.
    pub(crate) fn revoke(&self, which: Which<'_>) -> Vec<SessionId> {
        let mut gone = Vec::new();
        self.lock().retain(|_, r| {
            let hit = match &which {
                Which::Session(s) => &r.session == *s,
                Which::Task(t) => &r.task == *t,
                Which::Worker(w) => &r.worker == *w,
            };
            if hit {
                r.revoked.send_replace(true);
                gone.push(r.session.clone());
            }
            !hit
        });
        gone
    }

    fn find(&self, bearer: &str) -> Option<Arc<Rec>> {
        self.lock().get(&key(bearer)).cloned()
    }
}

fn key(bearer: &str) -> [u8; 32] {
    *blake3::hash(bearer.as_bytes()).as_bytes()
}

impl Broker {
    /// The lease for a session starting on `worker`, if its agent login asks the broker for one
    /// and the vault has a token. Called under the state lock: no I/O here; audit afterwards.
    pub(crate) fn lease_for(
        &self,
        login: muster_proto::AgentLogin,
        session: &SessionId,
        task: &TaskId,
        worker: &WorkerId,
    ) -> (Option<Lease>, Option<Secret>) {
        use muster_proto::AgentLogin;
        let Some(token) = self.0.vault.lendable(now_ms()) else {
            return (None, None); // Stage 1: the worker's own login.
        };
        match login {
            AgentLogin::BrokerProxy => (
                Some(Lease {
                    base_url: format!("http://127.0.0.1:{}{PREFIX}", self.port()),
                    bearer: self.0.leases.issue(session, task, worker),
                }),
                None,
            ),
            AgentLogin::BrokerEnv => (None, Some(token)),
            AgentLogin::Own => (None, None),
        }
    }

    /// Revoke leases and audit each one (never the bearer or the token).
    pub(crate) async fn revoke_leases(&self, which: Which<'_>, reason: &str) {
        for s in self.0.leases.revoke(which) {
            self.record_detail("broker", "lease.revoke", &s.0, format!("reason={reason}"))
                .await;
        }
    }

    /// After a disconnect: if the worker is still gone after the grace time, its leases end.
    pub(crate) fn revoke_if_gone(&self, worker: &WorkerId) {
        let (b, w) = (self.clone(), worker.clone());
        tokio::spawn(async move {
            tokio::time::sleep(WORKER_GRACE).await;
            if !b.state().conns.contains_key(&w) {
                b.revoke_leases(Which::Worker(&w), "worker.gone").await;
            }
        });
    }
}

fn error(status: StatusCode, kind: &str, message: &str) -> Response {
    let body = serde_json::json!({"type": "error", "error": {"type": kind, "message": message}});
    (status, axum::Json(body)).into_response()
}

fn presented(h: &HeaderMap) -> Option<&str> {
    h.get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .or_else(|| h.get("x-api-key").and_then(|v| v.to_str().ok()))
}

/// `ANY /lease/anthropic/*`: the credential proxy.
pub(crate) async fn proxy(State(b): State<Broker>, req: Request) -> Response {
    // A browser page must never reach the proxy (SP-1 rule 5).
    if req.headers().contains_key(header::ORIGIN) {
        return error(
            StatusCode::FORBIDDEN,
            "permission_error",
            "browser origin refused",
        );
    }
    let Some(rec) = presented(req.headers()).and_then(|t| b.0.leases.find(t)) else {
        return error(
            StatusCode::FORBIDDEN,
            "permission_error",
            "lease revoked by broker",
        );
    };
    let Some(token) = b.0.vault.lendable(now_ms()) else {
        return error(
            StatusCode::FORBIDDEN,
            "permission_error",
            "no login in the broker's vault: sign in again on the website",
        );
    };
    let Ok(permit) = rec.permits.clone().try_acquire_owned() else {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limit_error",
            "too many requests in flight for this lease",
        );
    };
    let mut revoked = rec.revoked.subscribe();
    drop(rec);
    let pq = req
        .uri()
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");
    let rest = pq.strip_prefix(PREFIX).unwrap_or("/");
    let rest = if rest.starts_with('/') { rest } else { "/" };
    let url = format!("{}{rest}", b.0.leases.upstream);
    let method = req.method().clone();
    let Some(headers) = upstream_headers(req.headers(), &token) else {
        return error(StatusCode::BAD_REQUEST, "invalid_request_error", "headers");
    };
    let body = match axum::body::to_bytes(req.into_body(), MAX_BODY).await {
        Ok(body) => body,
        Err(_) => {
            return error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "invalid_request_error",
                "request body too large",
            );
        }
    };
    // Revoked while the body was read.
    if *revoked.borrow() {
        return error(
            StatusCode::FORBIDDEN,
            "permission_error",
            "lease revoked by broker",
        );
    }
    let sent =
        b.0.leases
            .client
            .request(method, url)
            .headers(headers)
            .body(body)
            .send();
    let resp = tokio::select! {
        r = sent => match r {
            Ok(r) => r,
            Err(e) => {
                // The error names the URL at most; never a header.
                tracing::warn!(error = %e.without_url(), "lease proxy: upstream unreachable");
                return error(StatusCode::BAD_GATEWAY, "api_error", "upstream unreachable");
            }
        },
        _ = revoked.wait_for(|r| *r) => {
            return error(StatusCode::FORBIDDEN, "permission_error", "lease revoked by broker");
        }
    };
    let mut out = Response::builder().status(resp.status());
    for (k, v) in resp.headers() {
        if !DROP_RESPONSE.contains(&k.as_str()) {
            out = out.header(k, v);
        }
    }
    let flow = Flow {
        up: Box::pin(resp.bytes_stream()),
        revoked,
        _permit: permit,
        done: false,
    };
    let stream = futures_util::stream::unfold(flow, |mut f| async move {
        if f.done {
            return None;
        }
        let next = tokio::select! {
            biased;
            _ = f.revoked.wait_for(|r| *r) => Err("lease revoked"),
            chunk = f.up.next() => match chunk {
                Some(Ok(bytes)) => Ok(Some(bytes)),
                Some(Err(_)) => Err("upstream stream failed"),
                None => Ok(None),
            },
        };
        match next {
            Ok(Some(bytes)) => Some((Ok(bytes), f)),
            Ok(None) => None,
            Err(why) => {
                // Cut the stream: the client sees a broken body, then 403 on its retry.
                f.done = true;
                Some((Err(std::io::Error::other(why)), f))
            }
        }
    });
    out.body(Body::from_stream(stream)).unwrap_or_else(|_| {
        error(
            StatusCode::BAD_GATEWAY,
            "api_error",
            "bad upstream response",
        )
    })
}

/// One streamed answer. Holds its in-flight permit until the body ends or is dropped.
struct Flow {
    up: std::pin::Pin<
        Box<dyn futures_util::Stream<Item = reqwest::Result<Bytes>> + Send + 'static>,
    >,
    revoked: watch::Receiver<bool>,
    _permit: OwnedSemaphorePermit,
    done: bool,
}

/// The caller's headers minus credentials and hop-by-hop ones, plus the vault token and the
/// OAuth beta merged into any `anthropic-beta` the caller sent.
fn upstream_headers(h: &HeaderMap, token: &Secret) -> Option<HeaderMap> {
    let mut up = HeaderMap::new();
    for (k, v) in h {
        if !DROP_REQUEST.contains(&k.as_str()) {
            up.append(k.clone(), v.clone());
        }
    }
    let mut betas: Vec<&str> = h
        .get_all("anthropic-beta")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if !betas.contains(&OAUTH_BETA) {
        betas.push(OAUTH_BETA);
    }
    up.insert(
        HeaderName::from_static("anthropic-beta"),
        HeaderValue::from_str(&betas.join(",")).ok()?,
    );
    let mut auth = HeaderValue::from_str(&format!("Bearer {}", token.0)).ok()?;
    auth.set_sensitive(true);
    up.insert(header::AUTHORIZATION, auth);
    Some(up)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_swap_the_bearer_and_merge_the_beta() {
        let mut h = HeaderMap::new();
        h.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer lease"),
        );
        h.insert("x-api-key", HeaderValue::from_static("lease"));
        h.insert("anthropic-beta", HeaderValue::from_static("a-1, b-2"));
        h.insert("anthropic-version", HeaderValue::from_static("2023-06-01"));
        h.insert(header::HOST, HeaderValue::from_static("127.0.0.1"));
        let up = upstream_headers(&h, &Secret("real".into())).unwrap();
        assert_eq!(up[header::AUTHORIZATION], "Bearer real");
        assert!(up.get("x-api-key").is_none() && up.get(header::HOST).is_none());
        assert_eq!(up["anthropic-beta"], "a-1,b-2,oauth-2025-04-20");
        assert_eq!(up["anthropic-version"], "2023-06-01");
        h.insert("anthropic-beta", HeaderValue::from_static(OAUTH_BETA));
        let up = upstream_headers(&h, &Secret("real".into())).unwrap();
        assert_eq!(up["anthropic-beta"], OAUTH_BETA);
    }

    #[test]
    fn revoke_by_task_ends_only_that_lease() {
        let l = Leases::new(ANTHROPIC.into());
        let w = WorkerId("w-1".into());
        let a = l.issue(&SessionId("s-1".into()), &TaskId("t-1".into()), &w);
        let c = l.issue(&SessionId("s-2".into()), &TaskId("t-2".into()), &w);
        assert!(l.find(&a.0).is_some());
        assert_eq!(
            l.revoke(Which::Task(&TaskId("t-1".into()))),
            vec![SessionId("s-1".into())]
        );
        assert!(l.find(&a.0).is_none() && l.find(&c.0).is_some());
        assert_eq!(l.revoke(Which::Worker(&w)).len(), 1);
        assert!(l.find(&c.0).is_none());
    }
}
