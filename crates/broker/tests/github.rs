//! The GitHub forge and the App setup helper against a local fake GitHub (axum). No real GitHub.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use muster_broker::forge::{Forge, Merged};
use muster_broker::{Config, GitHubForge, GitHubSettings, GitHubUrls};
use muster_proto::api::{Me, Task, TaskKind, TaskStatus};
use muster_proto::{Agent, TaskId};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
struct Req {
    method: String,
    path: String,
    auth: String,
    body: String,
}

struct Fake {
    log: Mutex<Vec<Req>>,
    expires_at: Mutex<String>,
    minted: AtomicU64,
    pem: String,
}

impl Fake {
    fn requests(&self, method: &str, path: &str) -> Vec<Req> {
        self.log
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.method == method && r.path == path)
            .cloned()
            .collect()
    }
}

async fn handle(
    State(f): State<Arc<Fake>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let req = Req {
        method: method.to_string(),
        path: uri.path().to_string(),
        auth: headers
            .get("authorization")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default(),
        body: String::from_utf8_lossy(&body).to_string(),
    };
    f.log.lock().unwrap().push(req.clone());
    let user_ok = req.auth == "Bearer ghu_1";
    let p = req.path.as_str();
    let (status, v) = match (req.method.as_str(), p) {
        ("POST", p) if p.starts_with("/app/installations/") && p.ends_with("/access_tokens") => {
            let n = f.minted.fetch_add(1, Ordering::SeqCst) + 1;
            let exp = f.expires_at.lock().unwrap().clone();
            (
                StatusCode::CREATED,
                json!({"token": format!("ghs_{n}"), "expires_at": exp}),
            )
        }
        ("DELETE", "/installation/token") => return StatusCode::NO_CONTENT.into_response(),
        ("POST", "/repos/octo/test/pulls") => (
            StatusCode::CREATED,
            json!({"number": 7, "html_url": "https://github.example/octo/test/pull/7"}),
        ),
        ("POST", "/repos/octo/test/issues/7/labels") => (StatusCode::OK, json!([])),
        ("POST", "/login/oauth/access_token") if req.body.contains("code=c1") => {
            (StatusCode::OK, json!({"access_token": "ghu_1"}))
        }
        ("POST", "/login/oauth/access_token") => {
            (StatusCode::OK, json!({"error": "bad_verification_code"}))
        }
        ("GET", "/user") if user_ok => (StatusCode::OK, json!({"login": "octo"})),
        ("GET", "/user/installations") if user_ok => {
            (StatusCode::OK, json!({"installations": [{"id": 42}]}))
        }
        ("GET", "/user/installations/42/repositories") if user_ok => (
            StatusCode::OK,
            json!({"repositories": [{"full_name": "octo/test"}]}),
        ),
        ("POST", "/app-manifests/mc1/conversions") => (
            StatusCode::CREATED,
            json!({"id": 99, "slug": "muster-abc", "client_id": "Iv1.abc",
                   "client_secret": "shh", "webhook_secret": null, "pem": f.pem}),
        ),
        _ => (StatusCode::NOT_FOUND, json!({"message": "Not Found"})),
    };
    (status, axum::Json(v)).into_response()
}

struct Env {
    fake: Arc<Fake>,
    urls: GitHubUrls,
    dir: PathBuf,
    /// The App's public key, PKCS#1 DER, for checking JWTs.
    public_der: Vec<u8>,
    settings: GitHubSettings,
}

async fn run(dir: &Path, args: &[&str]) {
    let o = tokio::process::Command::new("openssl")
        .current_dir(dir)
        .args(args)
        .output()
        .await
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

async fn env() -> Env {
    let dir = common::temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    // A throwaway App key, PKCS#1 like GitHub's.
    run(&dir, &["genrsa", "-traditional", "-out", "app.pem", "2048"]).await;
    run(
        &dir,
        &[
            "rsa",
            "-in",
            "app.pem",
            "-RSAPublicKey_out",
            "-outform",
            "DER",
            "-out",
            "pub.der",
        ],
    )
    .await;
    let pem = std::fs::read_to_string(dir.join("app.pem")).unwrap();
    let public_der = std::fs::read(dir.join("pub.der")).unwrap();
    let fake = Arc::new(Fake {
        log: Mutex::new(Vec::new()),
        expires_at: Mutex::new("2999-01-01T00:00:00Z".into()),
        minted: AtomicU64::new(0),
        pem,
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let app = axum::Router::new()
        .fallback(handle)
        .with_state(fake.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    let settings = GitHubSettings {
        app_id: 99,
        client_id: "Iv1.abc".into(),
        client_secret: "shh".into(),
        private_key_path: dir.join("app.pem"),
        slug: "muster-abc".into(),
    };
    Env {
        fake,
        urls: GitHubUrls {
            api: base.clone(),
            web: base,
        },
        dir,
        public_der,
        settings,
    }
}

impl Env {
    /// A forge already signed in: installation 42 on octo/test.
    async fn installed_forge(&self) -> GitHubForge {
        std::fs::write(
            self.dir.join("github-installation.json"),
            r#"{"id": 42, "repository": "octo/test"}"#,
        )
        .unwrap();
        GitHubForge::open(self.settings.clone(), self.urls.clone(), &self.dir)
            .await
            .unwrap()
    }
}

/// RS256 over `header.claims`, signed by the App key; header and claims as GitHub wants them.
fn check_jwt(jwt: &str, public_der: &[u8]) {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let parts: Vec<&str> = jwt.split('.').collect();
    assert_eq!(parts.len(), 3);
    let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
    assert_eq!(header, json!({"alg": "RS256", "typ": "JWT"}));
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(claims["iss"], "99");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let (iat, exp) = (
        claims["iat"].as_u64().unwrap(),
        claims["exp"].as_u64().unwrap(),
    );
    assert!(iat <= now - 59 && iat >= now - 61, "{claims}");
    assert!(exp >= now + 539 && exp <= now + 541, "{claims}");
    let sig = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
    ring::signature::UnparsedPublicKey::new(
        &ring::signature::RSA_PKCS1_2048_8192_SHA256,
        public_der,
    )
    .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig)
    .unwrap();
}

/// A PKCS#8 key (`BEGIN PRIVATE KEY`) works as well as GitHub's PKCS#1.
#[tokio::test]
async fn a_pkcs8_app_key_signs_the_same_jwt() {
    let mut e = env().await;
    run(
        &e.dir,
        &[
            "pkcs8", "-topk8", "-nocrypt", "-in", "app.pem", "-out", "app8.pem",
        ],
    )
    .await;
    assert!(
        std::fs::read_to_string(e.dir.join("app8.pem"))
            .unwrap()
            .starts_with("-----BEGIN PRIVATE KEY-----")
    );
    e.settings.private_key_path = e.dir.join("app8.pem");
    let forge = e.installed_forge().await;
    forge.prepare(&TaskId("t-1".into())).await.unwrap();
    let mints = e
        .fake
        .requests("POST", "/app/installations/42/access_tokens");
    check_jwt(
        mints[0].auth.strip_prefix("Bearer ").unwrap(),
        &e.public_der,
    );
}

fn task(id: &str) -> Task {
    Task {
        id: TaskId(id.into()),
        title: "Add hello".into(),
        goal: "add hello.txt".into(),
        kind: TaskKind::Planned,
        status: TaskStatus::Working,
        worker: None,
        agent: Agent::Claude,
        branch: TaskId(id.into()).branch(),
        owned_paths: vec!["hello.txt".into()],
        pull_request: None,
        reason: Some("it is free".into()),
        plan: None,
    }
}

#[tokio::test]
async fn token_is_minted_for_one_repo_without_workflows_and_cached() {
    let e = env().await;
    let forge = e.installed_forge().await;
    let t1 = TaskId("t-1".into());
    assert!(forge.upstream(&t1).is_none());
    forge.prepare(&t1).await.unwrap();
    forge.prepare(&t1).await.unwrap();

    let mints = e
        .fake
        .requests("POST", "/app/installations/42/access_tokens");
    assert_eq!(mints.len(), 1, "the second prepare uses the cache");
    let body: Value = serde_json::from_str(&mints[0].body).unwrap();
    assert_eq!(
        body,
        json!({"repositories": ["test"],
               "permissions": {"contents": "write", "pull_requests": "write", "metadata": "read"}})
    );
    assert!(!mints[0].body.contains("workflows"));

    // The JWT is RS256, signed with the App key, issued by the App.
    check_jwt(
        mints[0].auth.strip_prefix("Bearer ").unwrap(),
        &e.public_der,
    );

    let up = forge.upstream(&t1).unwrap();
    assert_eq!(up.url, format!("{}/octo/test.git", e.urls.web));

    // A token close to its expiry is minted again.
    *e.fake.expires_at.lock().unwrap() = "2000-01-01T00:00:00Z".into();
    let t2 = TaskId("t-2".into());
    forge.prepare(&t2).await.unwrap();
    forge.prepare(&t2).await.unwrap();
    assert_eq!(
        e.fake
            .requests("POST", "/app/installations/42/access_tokens")
            .len(),
        3
    );
    // An expired token is never handed to the proxy.
    assert!(forge.upstream(&t2).is_none());
}

#[tokio::test]
async fn task_end_revokes_the_token_with_the_token_itself() {
    let e = env().await;
    let forge = e.installed_forge().await;
    let t = TaskId("t-1".into());
    forge.prepare(&t).await.unwrap();
    forge.release(&t).await;
    let deletes = e.fake.requests("DELETE", "/installation/token");
    assert_eq!(deletes.len(), 1);
    assert_eq!(deletes[0].auth, "Bearer ghs_1");
    assert!(forge.upstream(&t).is_none());
    forge.release(&t).await;
    assert_eq!(e.fake.requests("DELETE", "/installation/token").len(), 1);
}

#[tokio::test]
async fn pull_request_carries_the_handoff_block_and_the_label() {
    let e = env().await;
    let forge = e.installed_forge().await;
    let t = task("t-1");
    let pr = forge
        .open_pull_request(&t, "0123abcd", "Adds hello.txt")
        .await
        .unwrap();
    assert_eq!(pr.number, 7);
    assert_eq!(pr.url, "https://github.example/octo/test/pull/7");
    assert_eq!(pr.head, "muster/t-1");

    let pulls = e.fake.requests("POST", "/repos/octo/test/pulls");
    assert_eq!(pulls.len(), 1);
    assert_eq!(pulls[0].auth, "Bearer ghs_1");
    let body: Value = serde_json::from_str(&pulls[0].body).unwrap();
    assert_eq!(body["head"], "muster/t-1");
    assert_eq!(body["base"], "main");
    assert_eq!(body["title"], "Add hello");
    let text = body["body"].as_str().unwrap();
    assert!(
        text.starts_with("Adds hello.txt\n\n<!-- muster:handoff -->"),
        "{text}"
    );
    assert!(text.contains("- Task: `t-1` Add hello"), "{text}");
    assert!(text.contains("`muster/t-1` at `0123abcd`"), "{text}");
    assert!(text.contains("- Owned paths: `hello.txt`"), "{text}");
    assert!(
        text.trim_end().ends_with("<!-- /muster:handoff -->"),
        "{text}"
    );

    let labels = e.fake.requests("POST", "/repos/octo/test/issues/7/labels");
    assert_eq!(labels.len(), 1);
    assert_eq!(
        serde_json::from_str::<Value>(&labels[0].body).unwrap(),
        json!({"labels": ["muster"]})
    );
    // The person merges on github.com.
    assert_eq!(forge.merge(&pr).await.unwrap(), Merged::OnForge);
}

#[tokio::test]
async fn sign_in_callback_with_a_wrong_state_is_refused() {
    let e = env().await;
    let forge = GitHubForge::open(e.settings.clone(), e.urls.clone(), &e.dir)
        .await
        .unwrap();
    let mut config = Config::new(e.dir.clone());
    config.forge = Arc::new(forge);
    config.github = e.urls.clone();
    let tb = common::start_signed_out(e.dir.clone(), config).await;

    // Not installed yet: sign-in starts with installing the App.
    let (code, head, _) = tb.http("GET", "/api/auth/github", &[], "").await;
    assert_eq!(code, 303);
    let location = common::header(&head, "location");
    let prefix = format!("{}/apps/muster-abc/installations/new?state=", e.urls.web);
    let state = location.strip_prefix(&prefix).unwrap().to_string();

    let wrong = "/api/auth/github/callback?code=c1&installation_id=42&state=nope";
    let (code, head, _) = tb.http("GET", wrong, &[], "").await;
    assert_eq!(code, 400);
    assert!(common::header(&head, "set-cookie").is_empty());
    let (code, _, _) = tb
        .http("GET", "/api/auth/github/callback?code=c1", &[], "")
        .await;
    assert_eq!(code, 400, "no state at all");
    assert_eq!(tb.audited("auth.refused", "sign-in").await, 2);
    assert!(
        e.fake
            .requests("POST", "/login/oauth/access_token")
            .is_empty()
    );

    let right = format!(
        "/api/auth/github/callback?code=c1&installation_id=42&setup_action=install&state={state}"
    );
    let (code, head, _) = tb.http("GET", &right, &[], "").await;
    assert_eq!(code, 303);
    let cookie = common::header(&head, "set-cookie");
    let cookie = cookie.split(';').next().unwrap().to_string();
    let (_, _, body) = tb.http("GET", "/api/me", &[("cookie", &cookie)], "").await;
    let me: Me = serde_json::from_str(&body).unwrap();
    assert!(me.signed_in);
    assert_eq!(me.user.as_deref(), Some("octo"));
    assert_eq!(me.repository.as_deref(), Some("octo/test"));
    assert_eq!(me.forge, muster_proto::api::ForgeKind::Github);

    // The state is good once.
    let (code, _, _) = tb.http("GET", &right, &[], "").await;
    assert_eq!(code, 400);

    // Installed now: sign-in is the App's user authorization.
    let (_, head, _) = tb.http("GET", "/api/auth/github", &[], "").await;
    let location = common::header(&head, "location");
    assert!(
        location.starts_with(&format!(
            "{}/login/oauth/authorize?client_id=Iv1.abc&redirect_uri=http%3A%2F%2F127.0.0.1%3A{}%2Fapi%2Fauth%2Fgithub%2Fcallback&state=",
            e.urls.web, tb.port
        )),
        "{location}"
    );
}

#[tokio::test]
async fn setup_creates_the_app_from_the_manifest() {
    use std::os::unix::fs::PermissionsExt;
    let e = env().await;
    let data = e.dir.join("data");
    let mut config = Config::new(data.clone());
    config.github = e.urls.clone();
    // Signed out: no setup page, so no setup `state` to steal.
    let out = common::temp_dir();
    let mut out_config = Config::new(out.clone());
    out_config.github = e.urls.clone();
    let signed_out = common::start_signed_out(out, out_config).await;
    let (code, _, html) = signed_out.http("GET", "/setup/github", &[], "").await;
    assert_eq!(code, 401);
    assert!(!html.contains("state="));

    let tb = common::start_in(data.clone(), config).await;
    let cookie = tb.cookie.clone();
    let me = [("cookie", cookie.as_str())];

    let (code, _, html) = tb.http("GET", "/setup/github", &me, "").await;
    assert_eq!(code, 200);
    let action = format!("action=\"{}/settings/apps/new?state=", e.urls.web);
    let at = html.find(&action).unwrap() + action.len();
    let state: String = html[at..].chars().take_while(|c| *c != '"').collect();
    assert!(html.contains("&quot;request_oauth_on_install&quot;:true"));
    assert!(html.contains(&format!(
        "&quot;callback_urls&quot;:[&quot;http://127.0.0.1:{}/api/auth/github/callback&quot;]",
        tb.port
    )));
    assert!(!html.contains("workflows&quot;:"));

    let (code, _, _) = tb
        .http("GET", "/setup/github/callback?code=mc1&state=nope", &me, "")
        .await;
    assert_eq!(code, 400);
    assert!(!data.join("github-app.json").exists());

    let (code, _, body) = tb
        .http(
            "GET",
            &format!("/setup/github/callback?code=mc1&state={state}"),
            &me,
            "",
        )
        .await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(
        e.fake
            .requests("POST", "/app-manifests/mc1/conversions")
            .len(),
        1
    );
    let app = data.join("github-app.json");
    let settings = GitHubSettings::load(&app).await.unwrap();
    assert_eq!(settings.app_id, 99);
    assert_eq!(settings.slug, "muster-abc");
    assert_eq!(settings.client_id, "Iv1.abc");
    assert_eq!(settings.client_secret, "shh");
    assert_eq!(
        std::fs::read_to_string(&settings.private_key_path).unwrap(),
        e.fake.pem
    );
    for f in [&app, &settings.private_key_path] {
        let mode = std::fs::metadata(f).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{}", f.display());
    }
    // The written files are enough to start the GitHub forge.
    GitHubForge::open(settings, e.urls.clone(), &data)
        .await
        .unwrap();
    // A second visit does not offer to create another App.
    let (_, _, html) = tb.http("GET", "/setup/github", &me, "").await;
    assert!(!html.contains("<form"));
}
