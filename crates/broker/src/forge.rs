//! The forge: where pull requests open and merge, and who signs in. GitHub (the App) and the
//! fake forge (`git http-backend`) are added later behind this trait; Alpha ships a stub that
//! records pull requests in memory and signs in a local user.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use muster_proto::api::{PullRequest, Task};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, thiserror::Error)]
pub enum ForgeError {
    #[error("sign-in failed: {0}")]
    SignIn(String),
    #[error("{0}")]
    Other(String),
}

pub trait Forge: Send + Sync + 'static {
    /// The repository chosen at sign-in, `owner/name`.
    fn repository(&self) -> Option<String>;
    /// Where GET `/api/auth/github` sends the browser. `callback` is the broker's callback URL.
    fn sign_in_url(&self, callback: &str) -> String;
    /// Finish sign-in with the code from the callback; returns the user name.
    fn sign_in<'a>(&'a self, code: Option<&'a str>) -> BoxFuture<'a, Result<String, ForgeError>>;
    fn open_pull_request<'a>(
        &'a self,
        task: &'a Task,
        head: &'a str,
        summary: &'a str,
    ) -> BoxFuture<'a, Result<PullRequest, ForgeError>>;
    fn merge<'a>(&'a self, pull_request: &'a PullRequest) -> BoxFuture<'a, Result<(), ForgeError>>;
}

/// Records pull requests in memory. Signs in a local user without asking anything.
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

    fn sign_in_url(&self, callback: &str) -> String {
        callback.to_string()
    }

    fn sign_in<'a>(&'a self, _code: Option<&'a str>) -> BoxFuture<'a, Result<String, ForgeError>> {
        Box::pin(async { Ok("local".to_string()) })
    }

    fn open_pull_request<'a>(
        &'a self,
        task: &'a Task,
        head: &'a str,
        _summary: &'a str,
    ) -> BoxFuture<'a, Result<PullRequest, ForgeError>> {
        Box::pin(async move {
            let mut pulls = self.pulls.lock().unwrap_or_else(|e| e.into_inner());
            let pr = PullRequest {
                number: pulls.len() as u64 + 1,
                url: format!("stub://pull/{}", pulls.len() + 1),
                head: if head.is_empty() {
                    task.branch.clone()
                } else {
                    head.to_string()
                },
                merged: false,
            };
            pulls.push(pr.clone());
            Ok(pr)
        })
    }

    fn merge<'a>(&'a self, pull_request: &'a PullRequest) -> BoxFuture<'a, Result<(), ForgeError>> {
        Box::pin(async move {
            let mut pulls = self.pulls.lock().unwrap_or_else(|e| e.into_inner());
            match pulls.iter_mut().find(|p| p.number == pull_request.number) {
                Some(p) => {
                    p.merged = true;
                    Ok(())
                }
                None => Err(ForgeError::Other("no such pull request".into())),
            }
        })
    }
}
