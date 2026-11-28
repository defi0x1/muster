//! The Git proxy: holds no repository. The task is bound by the URL path
//! (`/task/<task>/<repo>/...`); the worker sends no credential and the proxy
//! adds the upstream one.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use base64::Engine;

use crate::{pack, pkt, policy};

#[derive(Clone, Debug)]
pub struct ProxyConfig {
    /// Base URL of the upstream, e.g. `http://127.0.0.1:9000`.
    pub upstream: String,
    /// The one repository this proxy serves, e.g. `repo.git`.
    pub repo: String,
    pub user: String,
    pub pass: String,
    /// Largest receive-pack request body (commands + pack) accepted.
    pub max_body: usize,
    pub max_blob: u64,
    /// Where temp repos for pack inspection go.
    pub tmp_root: PathBuf,
    /// Add `no-thin` to the receive-pack advertisement (off only to show why it is needed).
    pub advertise_no_thin: bool,
}

#[derive(Debug, Clone)]
pub struct PushLog {
    pub refs: Vec<String>,
    pub decision: String,
    pub body_bytes: usize,
    pub inspect: Duration,
}

pub struct ProxyState {
    pub cfg: ProxyConfig,
    client: reqwest::Client,
    auth: HeaderValue,
    pub log: Mutex<Vec<PushLog>>,
}

impl ProxyState {
    pub fn new(cfg: ProxyConfig) -> Arc<Self> {
        let auth = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", cfg.user, cfg.pass)));
        let mut auth = HeaderValue::from_str(&auth).unwrap();
        auth.set_sensitive(true);
        Arc::new(ProxyState { cfg, client: reqwest::Client::new(), auth, log: Mutex::new(Vec::new()) })
    }
}

pub fn router(st: Arc<ProxyState>) -> Router {
    Router::new()
        .route("/task/{task}/{repo}/info/refs", get(info_refs))
        .route("/task/{task}/{repo}/git-upload-pack", post(upload_pack))
        .route("/task/{task}/{repo}/git-receive-pack", post(receive_pack))
        .layer(DefaultBodyLimit::disable())
        .with_state(st)
}

fn check_route(st: &ProxyState, task: &str, repo: &str) -> Result<(), Response> {
    if !policy::valid_task(task) || repo != st.cfg.repo {
        return Err((StatusCode::NOT_FOUND, "unknown task or repository\n").into_response());
    }
    Ok(())
}

/// Request headers passed upstream. The worker's Authorization (if any) is dropped.
fn upstream_headers(h: &HeaderMap, auth: &HeaderValue) -> HeaderMap {
    let mut out = HeaderMap::new();
    for name in ["content-type", "content-encoding", "accept", "git-protocol", "user-agent"] {
        if let Some(v) = h.get(name) {
            out.insert(name, v.clone());
        }
    }
    out.insert(header::AUTHORIZATION, auth.clone());
    out
}

fn response_from(status: StatusCode, h: &HeaderMap, body: Body) -> Response {
    let mut resp = Response::builder().status(status);
    for name in ["content-type", "cache-control", "expires", "pragma"] {
        if let Some(v) = h.get(name) {
            resp = resp.header(name, v.clone());
        }
    }
    resp.body(body).unwrap()
}

fn streamed(resp: reqwest::Response) -> Response {
    let status = resp.status();
    let headers = resp.headers().clone();
    response_from(status, &headers, Body::from_stream(resp.bytes_stream()))
}

fn bad_gateway(e: impl std::fmt::Display) -> Response {
    (StatusCode::BAD_GATEWAY, format!("upstream: {e}\n")).into_response()
}

async fn info_refs(
    State(st): State<Arc<ProxyState>>,
    Path((task, repo)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = check_route(&st, &task, &repo) {
        return r;
    }
    let service = q.get("service").map(String::as_str).unwrap_or("");
    if service != "git-upload-pack" && service != "git-receive-pack" {
        return (StatusCode::FORBIDDEN, "only smart HTTP is supported\n").into_response();
    }
    let url = format!("{}/{}/info/refs?service={}", st.cfg.upstream, repo, service);
    let resp = match st.client.get(url).headers(upstream_headers(&headers, &st.auth)).send().await {
        Ok(r) => r,
        Err(e) => return bad_gateway(e),
    };
    if service == "git-receive-pack" && st.cfg.advertise_no_thin && resp.status() == StatusCode::OK {
        let status = resp.status();
        let h = resp.headers().clone();
        let body = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => return bad_gateway(e),
        };
        return match pkt::add_capability(&body, "no-thin") {
            Ok(b) => response_from(status, &h, Body::from(b)),
            Err(e) => bad_gateway(format!("bad advertisement: {e}")),
        };
    }
    streamed(resp)
}

async fn upload_pack(
    State(st): State<Arc<ProxyState>>,
    Path((task, repo)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if let Err(r) = check_route(&st, &task, &repo) {
        return r;
    }
    let url = format!("{}/{}/git-upload-pack", st.cfg.upstream, repo);
    let body = reqwest::Body::wrap_stream(body.into_data_stream());
    match st.client.post(url).headers(upstream_headers(&headers, &st.auth)).body(body).send().await {
        Ok(r) => streamed(r),
        Err(e) => bad_gateway(e),
    }
}

/// Reads the body up to `cap` bytes. Past the cap it keeps reading but drops
/// the bytes, so the client finishes sending and can read our refusal.
async fn read_capped(mut body: Body, cap: usize) -> Result<(Vec<u8>, usize), String> {
    use http_body_util::BodyExt;
    let mut buf = Vec::new();
    let mut total = 0usize;
    while let Some(frame) = body.frame().await {
        let Ok(chunk) = frame.map_err(|e| e.to_string())?.into_data() else { continue };
        total += chunk.len();
        let room = cap.saturating_sub(buf.len());
        buf.extend_from_slice(&chunk[..room.min(chunk.len())]);
    }
    Ok((buf, total))
}

fn refusal(caps: &[String], cmds: &[pkt::Command], reasons: &[Option<String>], summary: &str) -> Response {
    let body = pkt::rejection(caps, cmds, reasons, summary);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/x-git-receive-pack-result")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(body))
        .unwrap()
}

async fn receive_pack(
    State(st): State<Arc<ProxyState>>,
    Path((task, repo)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if let Err(r) = check_route(&st, &task, &repo) {
        return r;
    }
    let log = |refs: Vec<String>, decision: &str, body_bytes: usize, inspect: Duration| {
        eprintln!("[git-proxy] task={task} refs={refs:?} bytes={body_bytes} inspect={inspect:?} -> {decision}");
        st.log.lock().unwrap().push(PushLog { refs, decision: decision.to_string(), body_bytes, inspect });
    };
    if headers.get(header::CONTENT_ENCODING).is_some_and(|v| v != "identity") {
        // git never compresses receive-pack requests; refuse rather than inspect blind.
        return (StatusCode::UNSUPPORTED_MEDIA_TYPE, "compressed push body not supported\n").into_response();
    }

    let (buf, total) = match read_capped(body, st.cfg.max_body).await {
        Ok(x) => x,
        Err(e) => return (StatusCode::BAD_REQUEST, format!("{e}\n")).into_response(),
    };
    let req = match pkt::parse_push(&buf) {
        Ok(r) => r,
        Err(e) => {
            let s = format!("cannot read the push: {e}");
            log(vec![], &s, total, Duration::ZERO);
            return refusal(&[], &[], &[], &s);
        }
    };
    let refs: Vec<String> = req.commands.iter().map(|c| c.refname.clone()).collect();
    if total > st.cfg.max_body {
        let s = format!("push is {total} bytes, over the {} byte limit", st.cfg.max_body);
        log(refs, &s, total, Duration::ZERO);
        return refusal(&req.caps, &req.commands, &vec![Some(s.clone()); req.commands.len()], &s);
    }
    if !req.commands.is_empty() {
        if let Some((reasons, summary)) = policy::check_commands(&task, &req) {
            log(refs, &summary, total, Duration::ZERO);
            return refusal(&req.caps, &req.commands, &reasons, &summary);
        }
        // Exactly one command now, for the task's own branch.
        let cmd = req.commands[0].clone();
        let pack_bytes = Bytes::copy_from_slice(&buf[req.pack_offset..]);
        let (max_blob, tmp_root) = (st.cfg.max_blob, st.cfg.tmp_root.clone());
        let t = Instant::now();
        let res = tokio::task::spawn_blocking(move || pack::inspect(&pack_bytes, &cmd, max_blob, &tmp_root)).await;
        let inspect = t.elapsed();
        match res {
            Ok(Ok(_)) => log(refs, "forwarded", total, inspect),
            Ok(Err(s)) => {
                log(refs, &s, total, inspect);
                return refusal(&req.caps, &req.commands, &[Some(s.clone())], &s);
            }
            Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, format!("{e}\n")).into_response(),
        }
    }

    // Forward the exact bytes we read.
    let url = format!("{}/{}/git-receive-pack", st.cfg.upstream, repo);
    match st.client.post(url).headers(upstream_headers(&headers, &st.auth)).body(buf).send().await {
        Ok(r) => streamed(r),
        Err(e) => bad_gateway(e),
    }
}
