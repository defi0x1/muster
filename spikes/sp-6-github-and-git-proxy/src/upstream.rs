//! Stand-in for GitHub: `git http-backend` (CGI) over a directory of bare
//! repos, behind a fixed Basic credential. Counts receive-pack POSTs that carry
//! commands, so tests can prove a refused push never reached it.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Router;
use base64::Engine;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub struct UpstreamState {
    pub root: PathBuf,
    pub auth: String,
    pub receive_posts: AtomicUsize,
}

impl UpstreamState {
    pub fn new(root: PathBuf, user: &str, pass: &str) -> Arc<Self> {
        let auth = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}")));
        Arc::new(UpstreamState { root, auth, receive_posts: AtomicUsize::new(0) })
    }
}

pub fn router(st: Arc<UpstreamState>) -> Router {
    Router::new().fallback(cgi).layer(DefaultBodyLimit::disable()).with_state(st)
}

async fn cgi(State(st): State<Arc<UpstreamState>>, method: Method, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    if headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) != Some(st.auth.as_str()) {
        return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Basic realm=\"upstream\"")], "credential required\n").into_response();
    }
    if method == Method::POST && uri.path().ends_with("/git-receive-pack") && body.len() > 4 {
        st.receive_posts.fetch_add(1, Ordering::SeqCst);
    }
    let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let mut cmd = tokio::process::Command::new("git");
    cmd.arg("http-backend")
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_PROJECT_ROOT", &st.root)
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REMOTE_USER", "muster-proxy")
        .env("REMOTE_ADDR", "127.0.0.1")
        .env("REQUEST_METHOD", method.as_str())
        .env("PATH_INFO", uri.path())
        .env("QUERY_STRING", uri.query().unwrap_or(""))
        .env("CONTENT_TYPE", h("content-type"))
        .env("CONTENT_LENGTH", body.len().to_string())
        .env("HTTP_CONTENT_ENCODING", h("content-encoding"))
        .env("GIT_PROTOCOL", h("git-protocol"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let mut stdin = child.stdin.take().unwrap();
    let writer = tokio::spawn(async move {
        let _ = stdin.write_all(&body).await;
    });
    let mut out = Vec::new();
    let _ = child.stdout.take().unwrap().read_to_end(&mut out).await;
    let _ = writer.await;
    let _ = child.wait().await;

    // CGI output: headers, blank line, body.
    let (head_end, sep) = match (find(&out, b"\r\n\r\n"), find(&out, b"\n\n")) {
        (Some(a), Some(b)) if b < a => (b, 2),
        (Some(a), _) => (a, 4),
        (None, Some(b)) => (b, 2),
        (None, None) => return (StatusCode::BAD_GATEWAY, "bad CGI output").into_response(),
    };
    let mut resp = Response::builder().status(StatusCode::OK);
    for line in String::from_utf8_lossy(&out[..head_end]).lines() {
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            if k.eq_ignore_ascii_case("status") {
                let code = v.split(' ').next().and_then(|c| c.parse().ok()).unwrap_or(500);
                resp = resp.status(code);
            } else {
                resp = resp.header(k.trim(), v);
            }
        }
    }
    resp.body(Body::from(out[head_end + sep..].to_vec())).unwrap()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}
