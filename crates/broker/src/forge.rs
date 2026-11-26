//! The forge: where pull requests open and merge, who signs in, and the upstream the Git proxy
//! forwards to. Two real implementations, chosen at startup: [`FakeForge`] (a bare repository
//! served by `git http-backend` inside the broker) and [`GitHubForge`] (the GitHub App). The
//! [`StubForge`] records pull requests in memory for tests that need no Git.

mod fake;
mod github;

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use muster_git_proxy::Credential;
use muster_proto::TaskId;
use muster_proto::api::{ForgeKind, PullRequest, Task};

pub use fake::FakeForge;
pub use github::{GitHubForge, GitHubSettings, GitHubUrls};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, thiserror::Error)]
pub enum ForgeError {
    #[error("sign-in failed: {0}")]
    SignIn(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Other(String),
}

/// What the sign-in callback brought back.
#[derive(Debug, Default, Clone, Copy)]
pub struct SignIn<'a> {
    pub code: Option<&'a str>,
    /// GitHub adds it when the person installed the App in the same flow.
    pub installation_id: Option<&'a str>,
}

/// Where the Git proxy forwards a task's requests, and the credential it adds.
#[derive(Debug, Clone)]
pub struct Upstream {
    pub url: String,
    pub credential: Credential,
}

/// What a merge did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merged {
    /// The forge merged it now.
    Done,
    /// The person merges on the forge's own website (GitHub).
    OnForge,
}

pub trait Forge: Send + Sync + 'static {
    /// The repository chosen at sign-in, `owner/name`.
    fn repository(&self) -> Option<String>;
    /// GitHub or a local forge; the website words its links by it.
    fn kind(&self) -> ForgeKind {
        ForgeKind::Fake
    }
    /// The broker's own base URL, `http://127.0.0.1:<port>`, once it listens.
    fn serving(&self, _base: &str) {}
    /// Extra routes the broker serves (the fake forge's repository). Merged at the root.
    fn routes(&self) -> axum::Router {
        axum::Router::new()
    }
    /// Where GET `/api/auth/github` sends the browser. `callback` is the broker's callback URL;
    /// `state` must come back on the callback (the broker checks it).
    fn sign_in_url(&self, callback: &str, state: &str) -> String;
    /// Finish sign-in; returns the user name.
    fn sign_in<'a>(&'a self, callback: SignIn<'a>) -> BoxFuture<'a, Result<String, ForgeError>>;
    /// The upstream for a task's Git requests, from memory. Must not block.
    fn upstream(&self, task: &TaskId) -> Option<Upstream>;
    /// Make sure a fresh credential for the task is ready (mints one if needed).
    fn prepare<'a>(&'a self, task: &'a TaskId) -> BoxFuture<'a, Result<(), ForgeError>>;
    /// The task ended: forget (and revoke) its credential.
    fn release<'a>(&'a self, task: &'a TaskId) -> BoxFuture<'a, ()>;
    /// `head` is the commit the worker pushed to the task's branch.
    fn open_pull_request<'a>(
        &'a self,
        task: &'a Task,
        head: &'a str,
        summary: &'a str,
    ) -> BoxFuture<'a, Result<PullRequest, ForgeError>>;
    fn merge<'a>(
        &'a self,
        pull_request: &'a PullRequest,
    ) -> BoxFuture<'a, Result<Merged, ForgeError>>;
}

/// Records pull requests in memory. Signs in a local user without asking anything. No Git.
#[derive(Default)]
pub struct StubForge {
    pulls: Mutex<Vec<PullRequest>>,
}

impl StubForge {
    pub fn pull_requests(&self) -> Vec<PullRequest> {
        self.pulls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Forge for StubForge {
    fn repository(&self) -> Option<String> {
        None
    }

    fn sign_in_url(&self, callback: &str, state: &str) -> String {
        format!("{callback}?state={}", encode(state))
    }

    fn sign_in<'a>(&'a self, _: SignIn<'a>) -> BoxFuture<'a, Result<String, ForgeError>> {
        Box::pin(async { Ok("local".to_string()) })
    }

    fn upstream(&self, _task: &TaskId) -> Option<Upstream> {
        None
    }

    fn prepare<'a>(&'a self, _task: &'a TaskId) -> BoxFuture<'a, Result<(), ForgeError>> {
        Box::pin(async { Ok(()) })
    }

    fn release<'a>(&'a self, _task: &'a TaskId) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    fn open_pull_request<'a>(
        &'a self,
        task: &'a Task,
        _head: &'a str,
        _summary: &'a str,
    ) -> BoxFuture<'a, Result<PullRequest, ForgeError>> {
        Box::pin(async move {
            let mut pulls = self.pulls.lock().unwrap_or_else(|e| e.into_inner());
            let pr = PullRequest {
                number: pulls.len() as u64 + 1,
                url: format!("stub://pull/{}", pulls.len() + 1),
                head: task.branch.clone(),
                merged: false,
            };
            pulls.push(pr.clone());
            Ok(pr)
        })
    }

    fn merge<'a>(
        &'a self,
        pull_request: &'a PullRequest,
    ) -> BoxFuture<'a, Result<Merged, ForgeError>> {
        Box::pin(async move {
            let mut pulls = self.pulls.lock().unwrap_or_else(|e| e.into_inner());
            match pulls.iter_mut().find(|p| p.number == pull_request.number) {
                Some(p) => {
                    p.merged = true;
                    Ok(Merged::Done)
                }
                None => Err(ForgeError::Other("no such pull request".into())),
            }
        })
    }
}

/// Percent-encodes everything but the unreserved characters (RFC 3986), for query strings.
pub(crate) fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
