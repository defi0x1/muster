//! SP-1 spike harness. Reads the owner's Claude credential JSON from stdin
//! (never from argv or a file), keeps only the access token in memory, and
//! never prints it: logs show at most a sha256 prefix.
//!
//! Modes:
//!   env   --var NAME [--n N] -- CMD...   child gets the access token in env var NAME
//!   proxy [--n N] [--revoke-after-secs S] [--revoke-mid-stream] [--revoke-status 401|403] -- CMD...
//!                                         child gets ANTHROPIC_BASE_URL=loopback proxy and
//!                                         a random per-run session bearer; proxy adds the real token
//!   (env and proxy also take --env K=V for extra non-secret child env)
//!   bench [--n N]                         count_tokens latency: direct vs through the proxy
//!
//! Every child: env cleared, fresh empty CLAUDE_CONFIG_DIR, HTTPS_PROXY pointed at an
//! in-process CONNECT logger (hosts only), lsof polled for direct non-loopback sockets.

use axum::{body::Body, extract::{Request, State}, http::{HeaderMap, HeaderValue, StatusCode}, response::Response, Router};
use bytes::Bytes;
use futures_util::StreamExt;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet, io::Read, path::{Path, PathBuf}, process::Stdio,
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex}, time::{Duration, Instant},
};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpListener, TcpStream}, sync::watch};

const SCRATCH: &str = "/tmp/muster-sp1";
/// Where the Claude Code installer puts `claude`.
fn claude_bin_dir() -> String {
    format!("{}/.local/bin", std::env::var("HOME").unwrap_or_default())
}
const UPSTREAM: &str = "https://api.anthropic.com";
const OAUTH_BETA: &str = "oauth-2025-04-20";

fn tag(s: &str) -> String { format!("sha256:{}", &hex(&Sha256::digest(s.as_bytes()))[..8]) }
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn redact(text: &str, secrets: &[&str]) -> String {
    let mut t = text.to_string();
    for s in secrets { if !s.is_empty() { t = t.replace(s, &format!("<{}>", tag(s))); } }
    t
}

static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn ms() -> u128 { START.get().unwrap().elapsed().as_millis() }
macro_rules! log { ($($a:tt)*) => { println!("[{:>7}ms] {}", ms(), format!($($a)*)) } }

fn read_access_token() -> String {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).expect("stdin");
    let v: serde_json::Value = serde_json::from_str(&s).expect("credential json on stdin");
    let tok = v["claudeAiOauth"]["accessToken"].as_str().expect("claudeAiOauth.accessToken").to_string();
    // refresh token and everything else are dropped here and never used.
    drop(v); s.clear();
    tok
}

// ---------------- CONNECT logger (hosts only) ----------------
async fn connect_logger(hosts: Arc<Mutex<Vec<String>>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut c, _)) = l.accept().await else { continue };
            let hosts = hosts.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut b = [0u8; 1024];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match c.read(&mut b).await { Ok(0) | Err(_) => return, Ok(n) => buf.extend_from_slice(&b[..n]) }
                    if buf.len() > 16384 { return; }
                }
                let head = String::from_utf8_lossy(&buf);
                let mut parts = head.split_whitespace();
                let (m, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("").to_string());
                if m != "CONNECT" {
                    log!("egress NON-CONNECT {m} (host of {}) refused", target.split('/').nth(2).unwrap_or("?"));
                    hosts.lock().unwrap().push(format!("plain-http:{}", target.split('/').nth(2).unwrap_or("?")));
                    let _ = c.write_all(b"HTTP/1.1 502 Bad Gateway\r\ncontent-length: 0\r\n\r\n").await;
                    return;
                }
                log!("egress CONNECT {target}");
                hosts.lock().unwrap().push(target.clone());
                let Ok(mut up) = TcpStream::connect(&target).await else { return };
                let _ = c.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await;
                let _ = tokio::io::copy_bidirectional(&mut c, &mut up).await;
            });
        }
    });
    port
}

// ---------------- credential proxy ----------------
struct Proxy {
    real: String,
    session: String,
    revoked: AtomicBool,
    revoke_tx: watch::Sender<bool>,
    revoke_mid_stream: bool,
    revoke_status: u16,
    revoked_at: Mutex<Option<u128>>,
    ctr: AtomicU64,
    client: reqwest::Client,
}
impl Proxy {
    fn revoke(&self, why: &str) {
        if !self.revoked.swap(true, Ordering::SeqCst) {
            *self.revoked_at.lock().unwrap() = Some(ms());
            log!("REVOKE ({why})");
            let _ = self.revoke_tx.send(true);
        }
    }
}

fn err_json(status: StatusCode, kind: &str, msg: &str) -> Response {
    Response::builder().status(status).header("content-type", "application/json")
        .body(Body::from(format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{msg}"}}}}"#))).unwrap()
}

async fn handle(State(st): State<Arc<Proxy>>, req: Request) -> Response {
    let t0 = Instant::now();
    let id = st.ctr.fetch_add(1, Ordering::SeqCst);
    let method = req.method().clone();
    let pq = req.uri().path_and_query().map(|p| p.as_str().to_string()).unwrap_or("/".into());
    let path = req.uri().path().to_string();
    let h = req.headers();
    let presented = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|s| s.strip_prefix("Bearer "))
        .or_else(|| h.get("x-api-key").and_then(|v| v.to_str().ok()));
    if presented != Some(st.session.as_str()) {
        log!("#{id} {method} {path} -> 401 (wrong session bearer)");
        return err_json(StatusCode::UNAUTHORIZED, "authentication_error", "unknown session");
    }
    if h.contains_key("origin") {
        log!("#{id} {method} {path} -> 403 (browser origin)");
        return err_json(StatusCode::FORBIDDEN, "permission_error", "browser origin refused");
    }
    if st.revoked.load(Ordering::SeqCst) {
        log!("#{id} {method} {path} -> {} (lease revoked)", st.revoke_status);
        let kind = if st.revoke_status == 401 { "authentication_error" } else { "permission_error" };
        return err_json(StatusCode::from_u16(st.revoke_status).unwrap(), kind, "lease revoked by broker");
    }
    let mut up = HeaderMap::new();
    for (k, v) in h.iter() {
        match k.as_str() {
            "host" | "authorization" | "x-api-key" | "content-length" | "connection" | "proxy-authorization" | "anthropic-beta" => {}
            _ => { up.append(k.clone(), v.clone()); }
        }
    }
    let mut betas: Vec<String> = h.get_all("anthropic-beta").iter().filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(',').map(|x| x.trim().to_string())).filter(|s| !s.is_empty()).collect();
    let had_oauth = betas.iter().any(|b| b == OAUTH_BETA);
    if !had_oauth { betas.push(OAUTH_BETA.into()); }
    up.insert("anthropic-beta", HeaderValue::from_str(&betas.join(",")).unwrap());
    up.insert("authorization", HeaderValue::from_str(&format!("Bearer {}", st.real)).unwrap());
    let sid = h.get("x-claude-code-session-id").and_then(|v| v.to_str().ok()).map(|s| s[..8.min(s.len())].to_string()).unwrap_or("-".into());
    let body = match axum::body::to_bytes(req.into_body(), 64 << 20).await { Ok(b) => b, Err(_) => return err_json(StatusCode::BAD_REQUEST, "invalid_request_error", "body") };
    let resp = match st.client.request(method.clone(), format!("{UPSTREAM}{pq}")).headers(up).body(body).send().await {
        Ok(r) => r,
        Err(e) => { log!("#{id} upstream error: {e}"); return err_json(StatusCode::BAD_GATEWAY, "api_error", "upstream"); }
    };
    let upstream_ms = t0.elapsed().as_millis();
    let status = resp.status();
    let mut rl: Vec<String> = resp.headers().iter()
        .filter(|(k, _)| k.as_str().starts_with("anthropic-ratelimit-unified") && !k.as_str().ends_with("reset"))
        .map(|(k, v)| format!("{}={}", k.as_str().trim_start_matches("anthropic-ratelimit-unified-"), v.to_str().unwrap_or("?"))).collect();
    rl.sort();
    log!("#{id} {method} {path} sess={sid} oauth-beta-added={} -> {} headers in {upstream_ms}ms rl[{}]", !had_oauth, status.as_u16(), rl.join(" "));
    let mut rb = Response::builder().status(status.as_u16());
    for (k, v) in resp.headers() {
        if matches!(k.as_str(), "transfer-encoding" | "connection" | "content-length") { continue; }
        rb = rb.header(k, v);
    }
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(16);
    let mut revoke_rx = st.revoke_tx.subscribe();
    let st2 = st.clone();
    let is_msg = path.starts_with("/v1/messages") && !path.contains("count_tokens");
    tokio::spawn(async move {
        let mut s = resp.bytes_stream();
        let mut n = 0usize;
        loop {
            tokio::select! {
                _ = revoke_rx.changed() => {
                    log!("#{id} stream CUT by revoke after {n} bytes");
                    let _ = tx.send(Err(std::io::Error::other("lease revoked"))).await;
                    return;
                }
                c = s.next() => match c {
                    Some(Ok(b)) => {
                        n += b.len();
                        if tx.send(Ok(b)).await.is_err() { return; }
                        if st2.revoke_mid_stream && is_msg && n > 1500 { st2.revoke("mid-stream trigger"); }
                    }
                    Some(Err(e)) => { log!("#{id} upstream body error {e}"); let _ = tx.send(Err(std::io::Error::other("upstream"))).await; return; }
                    None => { log!("#{id} stream done {n} bytes total {}ms", t0.elapsed().as_millis()); return; }
                }
            }
        }
    });
    rb.body(Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx))).unwrap()
}

async fn start_proxy(real: String, revoke_mid_stream: bool, revoke_status: u16) -> (Arc<Proxy>, u16) {
    let mut sb = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut sb);
    let (revoke_tx, _) = watch::channel(false);
    let st = Arc::new(Proxy {
        real, session: format!("muster-lease-{}", hex(&sb)), revoked: AtomicBool::new(false), revoke_tx,
        revoke_mid_stream, revoke_status, revoked_at: Mutex::new(None), ctr: AtomicU64::new(0),
        client: reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap(),
    });
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let app = Router::new().fallback(handle).with_state(st.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (st, port)
}

// ---------------- child runner ----------------
fn fresh_dir(name: &str) -> PathBuf {
    let p = Path::new(SCRATCH).join(name);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn scan(dir: &Path, secrets: &[(&str, &str)], hits: &mut Vec<String>, files: &mut usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { scan(&p, secrets, hits, files); continue; }
        *files += 1;
        let Ok(data) = std::fs::read(&p) else { continue };
        for (name, s) in secrets {
            // full value, and a 16-char slice from the middle (catches partial/encoded copies poorly, but cheap)
            let mid = &s[s.len() / 2..s.len() / 2 + 16];
            for needle in [*s, mid] {
                if data.windows(needle.len()).any(|w| w == needle.as_bytes()) {
                    hits.push(format!("{} contains {name}", p.display()));
                    break;
                }
            }
        }
    }
}

fn keychain_claude_items() -> BTreeSet<String> {
    let out = std::process::Command::new("security").arg("dump-keychain").output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.contains("\"svce\"") && l.contains("Claude"))
        .map(|l| l.trim().to_string()).collect()
}

async fn run_children(label: &str, n: usize, extra_env: Vec<(String, String)>, cmd: &[String],
                      redact_list: &[&str], scan_list: &[(&str, &str)], env_value_to_probe: Option<&str>) {
    let hosts = Arc::new(Mutex::new(Vec::new()));
    let cport = connect_logger(hosts.clone()).await;
    let kc_before = keychain_claude_items();
    let work = fresh_dir(&format!("{label}-work"));
    let mut handles = Vec::new();
    let direct = Arc::new(Mutex::new(BTreeSet::new()));
    for i in 0..n {
        let cfg = fresh_dir(&format!("{label}-cfg{i}"));
        let mut c = tokio::process::Command::new(&cmd[0]);
        c.args(&cmd[1..]).current_dir(&work).env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", claude_bin_dir()))
            .env("HOME", std::env::var("HOME").unwrap())
            .env("TERM", "dumb")
            .env("CLAUDE_CONFIG_DIR", &cfg)
            .env("HTTPS_PROXY", format!("http://127.0.0.1:{cport}"))
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        for (k, v) in &extra_env { c.env(k, v); }
        let t0 = Instant::now();
        let child = c.spawn().expect("spawn");
        let pid = child.id().unwrap();
        log!("child {i} pid {pid} started, config dir {}", cfg.display());
        // lsof poller for direct (non-loopback) sockets
        let d2 = direct.clone();
        let done = Arc::new(AtomicBool::new(false));
        let done2 = done.clone();
        std::thread::spawn(move || while !done2.load(Ordering::SeqCst) {
            if let Ok(o) = std::process::Command::new("lsof").args(["-a", "-p", &pid.to_string(), "-iTCP", "-iUDP", "-n", "-P", "-Fn"]).output() {
                for l in String::from_utf8_lossy(&o.stdout).lines() {
                    if let Some(x) = l.strip_prefix('n') { if x.contains("->") && !x.contains("->127.0.0.1") && !x.contains("->[::1]") { d2.lock().unwrap().insert(x.to_string()); } }
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        });
        // ps eww probe: is the env value visible to other same-user processes?
        if let Some(v) = env_value_to_probe {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let o = std::process::Command::new("ps").args(["eww", "-p", &pid.to_string()]).output().unwrap();
            log!("child {i}: `ps eww` shows the env value to same-user processes: {}", String::from_utf8_lossy(&o.stdout).contains(v));
        }
        let secrets: Vec<String> = redact_list.iter().map(|s| s.to_string()).collect();
        handles.push(tokio::spawn(async move {
            let out = child.wait_with_output().await.unwrap();
            done.store(true, Ordering::SeqCst);
            let r: Vec<&str> = secrets.iter().map(|s| s.as_str()).collect();
            let so = redact(&String::from_utf8_lossy(&out.stdout), &r);
            let se = redact(&String::from_utf8_lossy(&out.stderr), &r);
            log!("child {i} exit {:?} after {}ms\n  stdout: {}\n  stderr: {}", out.status.code(), t0.elapsed().as_millis(),
                 tail(&so, 900), tail(&se, 900));
            cfg
        }));
    }
    let mut cfgs = Vec::new();
    for h in handles { cfgs.push(h.await.unwrap()); }
    let mut hits = Vec::new();
    let mut files = 0;
    for c in &cfgs { scan(c, scan_list, &mut hits, &mut files); }
    scan(&work, scan_list, &mut hits, &mut files);
    log!("disk scan: {files} files in config+work dirs, hits: {:?}", hits);
    let kc_after = keychain_claude_items();
    log!("keychain Claude items added: {:?} removed: {:?}", kc_after.difference(&kc_before).collect::<Vec<_>>(), kc_before.difference(&kc_after).collect::<Vec<_>>());
    let mut hs: Vec<String> = hosts.lock().unwrap().clone();
    hs.sort(); hs.dedup();
    log!("egress via HTTPS_PROXY (hosts): {:?}", hs);
    log!("direct non-loopback sockets seen by lsof: {:?}", direct.lock().unwrap());
}

fn tail(s: &str, n: usize) -> String { let c: Vec<char> = s.trim().chars().collect(); c[c.len().saturating_sub(n)..].iter().collect() }

fn median(v: &mut [u128]) -> u128 { v.sort(); v[v.len() / 2] }

#[tokio::main]
async fn main() {
    START.set(Instant::now()).unwrap();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().cloned().unwrap_or_default();
    let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let (opts, cmd) = (&args[1..split], if split < args.len() { &args[split + 1..] } else { &[][..] });
    let opt = |k: &str| opts.iter().position(|a| a == k).and_then(|i| opts.get(i + 1)).cloned();
    let flag = |k: &str| opts.iter().any(|a| a == k);
    let n: usize = opt("--n").map(|s| s.parse().unwrap()).unwrap_or(1);
    // --env K=V (repeatable, non-secret extra child env)
    let extra: Vec<(String, String)> = opts.windows(2).filter(|w| w[0] == "--env")
        .filter_map(|w| w[1].split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))).collect();
    let real = read_access_token();
    log!("access token loaded from stdin: {} (len {})", tag(&real), real.len());
    match mode.as_str() {
        "env" => {
            let var = opt("--var").expect("--var");
            let mut env = vec![(var, real.clone())];
            env.extend(extra.clone());
            run_children(&format!("env{n}"), n, env, cmd, &[&real], &[("access-token", &real)], Some(&real)).await;
        }
        "proxy" => {
            let (st, port) = start_proxy(real.clone(), flag("--revoke-mid-stream"), opt("--revoke-status").map(|s| s.parse().unwrap()).unwrap_or(401)).await;
            log!("proxy on 127.0.0.1:{port}, child session bearer {} (random, not the credential)", tag(&st.session));
            if let Some(s) = opt("--revoke-after-secs") {
                let st2 = st.clone();
                let secs: f64 = s.parse().unwrap();
                tokio::spawn(async move { tokio::time::sleep(Duration::from_secs_f64(secs)).await; st2.revoke("timer"); });
            }
            let mut env = vec![("ANTHROPIC_BASE_URL".to_string(), format!("http://127.0.0.1:{port}")), ("ANTHROPIC_AUTH_TOKEN".to_string(), st.session.clone())];
            env.extend(extra.clone());
            let label = format!("proxy{n}{}", if opt("--revoke-after-secs").is_some() || flag("--revoke-mid-stream") { "r" } else { "" });
            run_children(&label, n, env, cmd, &[&real, &st.session], &[("access-token", &real), ("session-bearer", &st.session)], Some(&real)).await;
            let ra = *st.revoked_at.lock().unwrap();
            if let Some(t) = ra { log!("revoked at {t}ms (child exit times above)"); }
        }
        "bench" => {
            let (st, port) = start_proxy(real.clone(), false, 401).await;
            let body = r#"{"model":"claude-haiku-4-5","messages":[{"role":"user","content":"hi"}]}"#;
            let direct = reqwest::Client::new();
            let via = reqwest::Client::new();
            let (mut d, mut p) = (Vec::new(), Vec::new());
            for i in 0..n + 1 {
                let t = Instant::now();
                let r1 = direct.post(format!("{UPSTREAM}/v1/messages/count_tokens")).bearer_auth(&real)
                    .header("anthropic-version", "2023-06-01").header("anthropic-beta", OAUTH_BETA).header("content-type", "application/json")
                    .body(body).send().await.unwrap();
                let s1 = r1.status(); let _ = r1.bytes().await; let e1 = t.elapsed().as_millis();
                let t = Instant::now();
                let r2 = via.post(format!("http://127.0.0.1:{port}/v1/messages/count_tokens")).bearer_auth(&st.session)
                    .header("anthropic-version", "2023-06-01").header("content-type", "application/json")
                    .body(body).send().await.unwrap();
                let s2 = r2.status(); let _ = r2.bytes().await; let e2 = t.elapsed().as_millis();
                println!("round {i}: direct {s1} {e1}ms | via proxy {s2} {e2}ms");
                if i > 0 { d.push(e1); p.push(e2); } // round 0 = connection warm-up
            }
            println!("median direct {}ms, via proxy {}ms (n={n}, warm connections)", median(&mut d), median(&mut p));
        }
        _ => eprintln!("usage: env|proxy|bench (see source header)"),
    }
}
