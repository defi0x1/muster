//! "Create the GitHub App" in one click (GitHub App manifest flow).
//!
//! GET `/setup/github` serves a page whose button POSTs a manifest to github.com. GitHub creates
//! the App and sends the browser to `/setup/github/callback?code=...&state=...`; the broker
//! exchanges the code (`POST /app-manifests/{code}/conversions`) and writes
//! `<data>/github-app.json` and the private key `<data>/github-app.pem`, both mode 0600.

use std::path::Path;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::forge::GitHubSettings;
use crate::{Broker, random_hex};

pub(crate) const APP_FILE: &str = "github-app.json";
const KEY_FILE: &str = "github-app.pem";

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn html(status: StatusCode, title: &str, body: &str) -> Response {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{t}</title>\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <style>body{{font:16px system-ui,sans-serif;max-width:40rem;margin:3rem auto;padding:0 1rem}}\
         button{{font:inherit;padding:.6rem 1.2rem}}code{{background:#eee;padding:0 .2rem}}</style>\
         </head><body><h1>{t}</h1>{body}</body></html>",
        t = escape(title)
    );
    (status, Html(html)).into_response()
}

/// The manifest: no webhook, no `workflows` permission, user authorization during install.
fn manifest(base: &str) -> Value {
    json!({
        "name": format!("Muster {}", random_hex(3)),
        "url": base,
        "redirect_url": format!("{base}/setup/github/callback"),
        "callback_urls": [format!("{base}/api/auth/github/callback")],
        "setup_url": format!("{base}/api/auth/github/callback"),
        "request_oauth_on_install": true,
        "public": false,
        "default_permissions": {
            "contents": "write",
            "pull_requests": "write",
            "metadata": "read"
        },
        "default_events": []
    })
}

/// GET `/setup/github`.
pub(crate) async fn page(State(b): State<Broker>) -> Response {
    if tokio::fs::try_exists(b.0.data_dir.join(APP_FILE))
        .await
        .unwrap_or(false)
    {
        return html(
            StatusCode::OK,
            "The GitHub App exists",
            &format!(
                "<p>This broker already has <code>{}</code>. Start it with \
                 <code>muster broker --github</code> and sign in.</p>",
                escape(&b.0.data_dir.join(APP_FILE).display().to_string())
            ),
        );
    }
    let state = random_hex(16);
    b.state().setup_states.add(state.clone());
    let base = format!("http://127.0.0.1:{}", b.port());
    let action = format!(
        "{}/settings/apps/new?state={}",
        b.0.github.web,
        crate::forge::encode(&state)
    );
    html(
        StatusCode::OK,
        "Create the GitHub App",
        &format!(
            "<p>Muster connects to GitHub as your own private GitHub App. This button creates it \
             on your account with: contents write, pull requests write, metadata read. No \
             workflows permission, no webhook.</p>\
             <form method=\"post\" action=\"{}\">\
             <input type=\"hidden\" name=\"manifest\" value=\"{}\">\
             <button type=\"submit\">Create the GitHub App</button></form>",
            escape(&action),
            escape(&manifest(&base).to_string())
        ),
    )
}

#[derive(Deserialize)]
pub(crate) struct Back {
    code: Option<String>,
    state: Option<String>,
}

/// GET `/setup/github/callback?code=...&state=...`.
pub(crate) async fn callback(State(b): State<Broker>, Query(q): Query<Back>) -> Response {
    let known = q
        .state
        .as_deref()
        .is_some_and(|s| b.state().setup_states.take(s));
    let Some(code) = q.code.filter(|_| known) else {
        b.record(
            "unknown",
            "setup.refused",
            "github-app",
            "kept",
            Some("auth.state"),
        )
        .await;
        return html(
            StatusCode::BAD_REQUEST,
            "Not started here",
            "<p>This App creation was not started from this broker. Open \
             <a href=\"/setup/github\">/setup/github</a> again.</p>",
        );
    };
    match convert(&b, &code).await {
        Ok(slug) => {
            b.record("You", "setup.github_app", &slug, "kept", None)
                .await;
            html(
                StatusCode::OK,
                "GitHub App created",
                &format!(
                    "<p>Created <code>{}</code>. Stop this broker and start it with \
                     <code>muster broker --github</code>, then sign in and install the App on \
                     one repository.</p>",
                    escape(&slug)
                ),
            )
        }
        Err(e) => {
            tracing::error!("creating the GitHub App: {e}");
            html(
                StatusCode::BAD_GATEWAY,
                "Could not create the App",
                &escape(&e),
            )
        }
    }
}

/// Exchanges the manifest code and writes the settings and the key. Returns the App's slug.
async fn convert(b: &Broker, code: &str) -> Result<String, String> {
    let app_file = b.0.data_dir.join(APP_FILE);
    if tokio::fs::try_exists(&app_file).await.unwrap_or(false) {
        return Err(format!("{} already exists", app_file.display()));
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .post(format!(
            "{}/app-manifests/{}/conversions",
            b.0.github.api,
            crate::forge::encode(code)
        ))
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .header("user-agent", "muster")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "GitHub answered {status}: {}",
            v["message"].as_str().unwrap_or("no message")
        ));
    }
    let (Some(app_id), Some(slug), Some(client_id), Some(client_secret), Some(pem)) = (
        v["id"].as_u64(),
        v["slug"].as_str(),
        v["client_id"].as_str(),
        v["client_secret"].as_str(),
        v["pem"].as_str(),
    ) else {
        return Err("GitHub's answer lacks id, slug, client_id, client_secret or pem".into());
    };
    let key_path = b.0.data_dir.join(KEY_FILE);
    write_private(&key_path, pem.as_bytes()).await?;
    let settings = GitHubSettings {
        app_id,
        client_id: client_id.into(),
        client_secret: client_secret.into(),
        private_key_path: key_path,
        slug: slug.into(),
    };
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    write_private(&app_file, text.as_bytes()).await?;
    Ok(slug.into())
}

/// Writes a file only its owner can read (0600).
async fn write_private(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    use tokio::io::AsyncWriteExt;
    let mut f = tokio::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .await
        .map_err(|e| format!("{}: {e}", path.display()))?;
    tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .await
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(data)
        .await
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.flush().await.map_err(|e| e.to_string())
}
