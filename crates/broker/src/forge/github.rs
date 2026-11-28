//! The GitHub App forge (ADR-007, ADR-018). Not tested against GitHub yet: see docs/engineering/setup.md.
//!
//! - Tokens: a JWT (RS256, the App's private key) buys an installation access token for the one
//!   repository with contents:write, pull_requests:write and metadata:read. Never `workflows`, so
//!   GitHub itself refuses workflow changes (second layer behind the Git proxy). One token per
//!   task, cached until shortly before it expires, revoked with `DELETE /installation/token` (the
//!   token authenticates its own revoke) when the task ends.
//! - Sign-in: the App's user authorization (OAuth web flow). The callback also brings the
//!   installation; the repository is the one repository it is installed on.
//! - Pull requests open through the REST API with a handoff block and a label. The person merges
//!   on github.com.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use muster_git_proxy::Credential;
use muster_proto::TaskId;
use muster_proto::api::{PullRequest, Task};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{BoxFuture, Forge, ForgeError, Merged, SignIn, Upstream, encode};
use crate::now_ms;

/// A token is re-minted when less than this is left.
const REFRESH_MARGIN_MS: u64 = 10 * 60 * 1000;
/// Label added to every pull request Muster opens.
pub const LABEL: &str = "muster";
/// The permissions every installation token asks for. Never `workflows`.
fn permissions() -> Value {
    json!({"contents": "write", "pull_requests": "write", "metadata": "read"})
}

/// `<data>/github-app.json`, written by `/setup/github` (or by hand).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubSettings {
    pub app_id: u64,
    pub client_id: String,
    pub client_secret: String,
    /// PEM file of the App's private key (mode 0600).
    pub private_key_path: PathBuf,
    pub slug: String,
}

impl GitHubSettings {
    pub async fn load(path: &Path) -> Result<Self, ForgeError> {
        let text = tokio::fs::read_to_string(path)
            .await
            .map_err(|e| ForgeError::Other(format!("reading {}: {e}", path.display())))?;
        serde_json::from_str(&text)
            .map_err(|e| ForgeError::Other(format!("{}: {e}", path.display())))
    }
}

/// GitHub's addresses. Tests point them at a local fake.
#[derive(Debug, Clone)]
pub struct GitHubUrls {
    /// REST API, `https://api.github.com`.
    pub api: String,
    /// Website, OAuth and Git over HTTPS, `https://github.com`.
    pub web: String,
}

impl Default for GitHubUrls {
    fn default() -> Self {
        GitHubUrls {
            api: "https://api.github.com".into(),
            web: "https://github.com".into(),
        }
    }
}

/// The installation chosen at sign-in, kept in `<data>/github-installation.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Installation {
    id: u64,
    /// `owner/name`.
    repository: String,
}

struct Token {
    value: String,
    expires_ms: u64,
}

pub struct GitHubForge {
    settings: GitHubSettings,
    urls: GitHubUrls,
    key: ring::signature::RsaKeyPair,
    client: reqwest::Client,
    install_file: PathBuf,
    install: Mutex<Option<Installation>>,
    tokens: Mutex<HashMap<TaskId, Token>>,
}

fn err(e: impl std::fmt::Display) -> ForgeError {
    ForgeError::Other(e.to_string())
}

/// The App's private key from PEM: PKCS#1 (`BEGIN RSA PRIVATE KEY`, what GitHub gives) or
/// PKCS#8 (`BEGIN PRIVATE KEY`).
fn rsa_key_from_pem(pem: &[u8]) -> Result<ring::signature::RsaKeyPair, ForgeError> {
    let bad = |why: &str| err(format!("the App private key is not an RSA PEM key: {why}"));
    let text = std::str::from_utf8(pem).map_err(|_| bad("not text"))?;
    let label = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("-----BEGIN ")?.strip_suffix("-----"))
        .ok_or_else(|| bad("no BEGIN line"))?;
    let body: String = text
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with("-----BEGIN "))
        .skip(1)
        .take_while(|l| !l.starts_with("-----END "))
        .collect();
    let der = STANDARD.decode(body).map_err(|_| bad("bad base64"))?;
    match label {
        "RSA PRIVATE KEY" => ring::signature::RsaKeyPair::from_der(&der),
        "PRIVATE KEY" => ring::signature::RsaKeyPair::from_pkcs8(&der),
        _ => return Err(bad(label)),
    }
    .map_err(|e| bad(&e.to_string()))
}

impl GitHubForge {
    /// Reads the private key and the saved installation (if any) from `data_dir`.
    pub async fn open(
        settings: GitHubSettings,
        urls: GitHubUrls,
        data_dir: &Path,
    ) -> Result<Self, ForgeError> {
        let pem = tokio::fs::read(&settings.private_key_path)
            .await
            .map_err(|e| {
                err(format!(
                    "reading the App private key {}: {e}",
                    settings.private_key_path.display()
                ))
            })?;
        let key = rsa_key_from_pem(&pem)?;
        let install_file = data_dir.join("github-installation.json");
        let install = match tokio::fs::read_to_string(&install_file).await {
            Ok(s) => serde_json::from_str(&s).ok(),
            Err(_) => None,
        };
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(err)?;
        Ok(GitHubForge {
            settings,
            urls,
            key,
            client,
            install_file,
            install: Mutex::new(install),
            tokens: Mutex::new(HashMap::new()),
        })
    }

    fn installation(&self) -> Option<Installation> {
        self.install
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The App's JWT: RS256, issued a minute in the past for clock drift, valid 9 minutes.
    fn jwt(&self) -> Result<String, ForgeError> {
        #[derive(Serialize)]
        struct Claims {
            iat: u64,
            exp: u64,
            iss: String,
        }
        let now = now_ms() / 1000;
        let claims = Claims {
            iat: now.saturating_sub(60),
            exp: now + 9 * 60,
            iss: self.settings.app_id.to_string(),
        };
        let b64 = |b: &[u8]| URL_SAFE_NO_PAD.encode(b);
        let input = format!(
            "{}.{}",
            b64(br#"{"alg":"RS256","typ":"JWT"}"#),
            b64(&serde_json::to_vec(&claims).map_err(err)?)
        );
        let mut sig = vec![0u8; self.key.public().modulus_len()];
        self.key
            .sign(
                &ring::signature::RSA_PKCS1_SHA256,
                &ring::rand::SystemRandom::new(),
                input.as_bytes(),
                &mut sig,
            )
            .map_err(|_| err("signing the App JWT failed"))?;
        Ok(format!("{input}.{}", b64(&sig)))
    }

    fn api(&self, method: Method, path: &str, bearer: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{}{path}", self.urls.api))
            .header("accept", "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28")
            .header("user-agent", "muster")
            .bearer_auth(bearer)
    }

    /// Mints an installation token for the one repository. The token is never logged.
    async fn mint(&self) -> Result<Token, ForgeError> {
        let inst = self
            .installation()
            .ok_or_else(|| err("sign in with GitHub first (no installation)"))?;
        let name = inst
            .repository
            .split_once('/')
            .map_or(inst.repository.as_str(), |(_, n)| n);
        let body = json!({"repositories": [name], "permissions": permissions()});
        let resp = self
            .api(
                Method::POST,
                &format!("/app/installations/{}/access_tokens", inst.id),
                &self.jwt()?,
            )
            .json(&body)
            .send()
            .await
            .map_err(err)?;
        let v = json_ok(resp, "minting an installation token").await?;
        let value = v["token"]
            .as_str()
            .ok_or_else(|| err("no token in GitHub's answer"))?
            .to_string();
        // GitHub tokens last an hour; trust the answer, else assume 55 minutes.
        let expires_ms = v["expires_at"]
            .as_str()
            .and_then(parse_utc)
            .unwrap_or_else(|| now_ms() + 55 * 60 * 1000);
        Ok(Token { value, expires_ms })
    }

    /// The task's token, minting one if there is none or it is about to expire.
    async fn token(&self, task: &TaskId) -> Result<String, ForgeError> {
        let now = now_ms();
        if let Some(t) = self
            .tokens
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(task)
            .filter(|t| t.expires_ms > now + REFRESH_MARGIN_MS)
        {
            return Ok(t.value.clone());
        }
        let t = self.mint().await?;
        let value = t.value.clone();
        self.tokens
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(task.clone(), t);
        tracing::info!(task = %task, "installation token minted");
        Ok(value)
    }

    async fn exchange_code(&self, code: &str) -> Result<String, ForgeError> {
        let form = format!(
            "client_id={}&client_secret={}&code={}",
            encode(&self.settings.client_id),
            encode(&self.settings.client_secret),
            encode(code)
        );
        let resp = self
            .client
            .post(format!("{}/login/oauth/access_token", self.urls.web))
            .header("accept", "application/json")
            .header("user-agent", "muster")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form)
            .send()
            .await
            .map_err(|e| ForgeError::SignIn(e.to_string()))?;
        let v = json_ok(resp, "exchanging the sign-in code").await?;
        match v["access_token"].as_str() {
            Some(t) => Ok(t.to_string()),
            None => Err(ForgeError::SignIn(
                v["error_description"]
                    .as_str()
                    .or(v["error"].as_str())
                    .unwrap_or("GitHub gave no token")
                    .to_string(),
            )),
        }
    }

    async fn get_user(&self, path: &str, user_token: &str) -> Result<Value, ForgeError> {
        let resp = self
            .api(Method::GET, path, user_token)
            .send()
            .await
            .map_err(|e| ForgeError::SignIn(e.to_string()))?;
        json_ok(resp, path).await
    }

    async fn save_installation(&self, inst: &Installation) -> Result<(), ForgeError> {
        let text = serde_json::to_string_pretty(inst).map_err(err)?;
        tokio::fs::write(&self.install_file, text)
            .await
            .map_err(err)?;
        *self.install.lock().unwrap_or_else(|e| e.into_inner()) = Some(inst.clone());
        Ok(())
    }
}

/// The JSON body of a 2xx answer, else an error naming what failed and GitHub's message.
async fn json_ok(resp: reqwest::Response, what: &str) -> Result<Value, ForgeError> {
    let status = resp.status();
    let text = resp.text().await.map_err(err)?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = v["message"].as_str().unwrap_or("no message");
        return Err(err(format!("{what}: GitHub answered {status}: {msg}")));
    }
    Ok(v)
}

/// The pull request description: the summary, then the handoff block (SPEC: reviewer and pull
/// request protocol, default).
pub fn pull_body(task: &Task, head: &str, summary: &str) -> String {
    let paths = task
        .owned_paths
        .iter()
        .map(|p| format!("`{p}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut s = String::new();
    if !summary.trim().is_empty() {
        s.push_str(summary.trim());
        s.push_str("\n\n");
    }
    s.push_str("<!-- muster:handoff -->\n");
    s.push_str("### Muster handoff\n\n");
    s.push_str(&format!("- Task: `{}` {}\n", task.id, task.title));
    s.push_str(&format!("- Goal: {}\n", task.goal));
    s.push_str(&format!("- Branch: `{}` at `{head}`\n", task.branch));
    if !paths.is_empty() {
        s.push_str(&format!("- Owned paths: {paths}\n"));
    }
    if let Some(r) = &task.reason {
        s.push_str(&format!("- Why this worker: {r}\n"));
    }
    s.push_str("<!-- /muster:handoff -->\n");
    s
}

/// `2016-07-11T22:14:10Z` to milliseconds since the epoch. UTC (`Z`) only.
fn parse_utc(s: &str) -> Option<u64> {
    let s = s.strip_suffix('Z')?;
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let time = time.split('.').next()?;
    let mut t = time.split(':').map(|x| x.parse::<i64>().ok());
    let (h, min, sec) = (t.next()??, t.next()??, t.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + h * 3600 + min * 60 + sec;
    u64::try_from(secs).ok().map(|s| s * 1000)
}

impl Forge for GitHubForge {
    fn kind(&self) -> muster_proto::api::ForgeKind {
        muster_proto::api::ForgeKind::Github
    }

    fn repository(&self) -> Option<String> {
        self.installation().map(|i| i.repository)
    }

    fn sign_in_url(&self, callback: &str, state: &str) -> String {
        match self.installation() {
            // Installed: the App's user authorization (OAuth web flow).
            Some(_) => format!(
                "{}/login/oauth/authorize?client_id={}&redirect_uri={}&state={}",
                self.urls.web,
                encode(&self.settings.client_id),
                encode(callback),
                encode(state)
            ),
            // Not installed yet: install on one repository; with "request user authorization
            // during installation" GitHub then sends the person to the callback with a code.
            None => format!(
                "{}/apps/{}/installations/new?state={}",
                self.urls.web,
                encode(&self.settings.slug),
                encode(state)
            ),
        }
    }

    fn sign_in<'a>(&'a self, cb: SignIn<'a>) -> BoxFuture<'a, Result<String, ForgeError>> {
        Box::pin(async move {
            let code = cb
                .code
                .ok_or_else(|| ForgeError::SignIn("GitHub sent no code".into()))?;
            let user_token = self.exchange_code(code).await?;
            let user = self.get_user("/user", &user_token).await?;
            let login = user["login"]
                .as_str()
                .ok_or_else(|| ForgeError::SignIn("GitHub sent no user name".into()))?
                .to_string();
            let list = self.get_user("/user/installations", &user_token).await?;
            let ids: Vec<u64> = list["installations"]
                .as_array()
                .map(|a| a.iter().filter_map(|i| i["id"].as_u64()).collect())
                .unwrap_or_default();
            let wanted = cb.installation_id.and_then(|s| s.parse::<u64>().ok());
            let id = match wanted {
                Some(w) if ids.contains(&w) => w,
                Some(_) => {
                    return Err(ForgeError::SignIn(
                        "that installation is not one you can reach".into(),
                    ));
                }
                None => *ids.first().ok_or_else(|| {
                    ForgeError::SignIn("install the Muster App on one repository first".into())
                })?,
            };
            let repos = self
                .get_user(
                    &format!("/user/installations/{id}/repositories"),
                    &user_token,
                )
                .await?;
            let names: Vec<String> = repos["repositories"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|r| r["full_name"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let [repository] = names.as_slice() else {
                return Err(ForgeError::SignIn(format!(
                    "install the App on exactly one repository (it is on {})",
                    names.len()
                )));
            };
            self.save_installation(&Installation {
                id,
                repository: repository.clone(),
            })
            .await?;
            Ok(login)
        })
    }

    fn upstream(&self, task: &TaskId) -> Option<Upstream> {
        let repo = self.installation()?.repository;
        let now = now_ms();
        let tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let t = tokens.get(task).filter(|t| t.expires_ms > now)?;
        Some(Upstream {
            url: format!("{}/{repo}.git", self.urls.web),
            credential: Credential::basic("x-access-token", &t.value).ok()?,
        })
    }

    fn prepare<'a>(&'a self, task: &'a TaskId) -> BoxFuture<'a, Result<(), ForgeError>> {
        Box::pin(async move { self.token(task).await.map(|_| ()) })
    }

    fn release<'a>(&'a self, task: &'a TaskId) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            let t = self
                .tokens
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(task);
            let Some(t) = t else { return };
            // The token authenticates its own revoke.
            match self
                .api(Method::DELETE, "/installation/token", &t.value)
                .send()
                .await
            {
                Ok(r) if r.status() == StatusCode::NO_CONTENT => {
                    tracing::info!(task = %task, "installation token revoked");
                }
                Ok(r) => tracing::warn!(task = %task, status = %r.status(), "token revoke refused"),
                Err(e) => tracing::warn!(task = %task, error = %e, "token revoke failed"),
            }
        })
    }

    fn open_pull_request<'a>(
        &'a self,
        task: &'a Task,
        head: &'a str,
        summary: &'a str,
    ) -> BoxFuture<'a, Result<PullRequest, ForgeError>> {
        Box::pin(async move {
            let repo = self
                .repository()
                .ok_or_else(|| err("sign in with GitHub first"))?;
            let token = self.token(&task.id).await?;
            let body = json!({
                "title": task.title,
                "head": task.branch,
                "base": "main",
                "body": pull_body(task, head, summary),
            });
            let resp = self
                .api(Method::POST, &format!("/repos/{repo}/pulls"), &token)
                .json(&body)
                .send()
                .await
                .map_err(err)?;
            let v = json_ok(resp, "opening the pull request").await?;
            let number = v["number"]
                .as_u64()
                .ok_or_else(|| err("no pull request number in GitHub's answer"))?;
            let url = v["html_url"].as_str().unwrap_or_default().to_string();
            let labelled = self
                .api(
                    Method::POST,
                    &format!("/repos/{repo}/issues/{number}/labels"),
                    &token,
                )
                .json(&json!({"labels": [LABEL]}))
                .send()
                .await;
            match labelled {
                Ok(r) if r.status().is_success() => {}
                Ok(r) => tracing::warn!(number, status = %r.status(), "adding the label failed"),
                Err(e) => tracing::warn!(number, error = %e, "adding the label failed"),
            }
            Ok(PullRequest {
                number,
                url,
                head: task.branch.clone(),
                merged: false,
            })
        })
    }

    fn merge<'a>(&'a self, _: &'a PullRequest) -> BoxFuture<'a, Result<Merged, ForgeError>> {
        // The person merges on github.com (docs/engineering/contract.md).
        Box::pin(async { Ok(Merged::OnForge) })
    }
}

#[cfg(test)]
mod tests {
    use super::parse_utc;

    #[test]
    fn parses_github_times() {
        assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_utc("2016-07-11T22:14:10Z"), Some(1_468_275_250_000));
        assert_eq!(parse_utc("2024-02-29T12:00:00.5Z"), Some(1_709_208_000_000));
        assert_eq!(parse_utc("2016-07-11T22:14:10+02:00"), None);
        assert_eq!(parse_utc("junk"), None);
    }
}
