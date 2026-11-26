//! The fake forge: a bare repository under `<data>/fake-forge/repo.git`, served inside the broker
//! by `git http-backend` behind a random credential only the Git proxy knows. Pull requests are
//! numbered records; merging merges the branch into `main` as a forge's button does.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

use muster_git_proxy::{Credential, FakeUpstream, RepoError, create_bare_repo, merge_into_main};
use muster_proto::TaskId;
use muster_proto::api::{PullRequest, Task};
use tokio::process::Command;

use super::{BoxFuture, Forge, ForgeError, Merged, SignIn, Upstream, encode};

/// Where the repository is served inside the broker.
const MOUNT: &str = "/fake-forge";

pub struct FakeForge {
    dir: PathBuf,
    repo: PathBuf,
    name: String,
    credential: Credential,
    upstream: FakeUpstream,
    base: OnceLock<String>,
    signed_in: Mutex<bool>,
    /// Serializes numbering and merges.
    lock: tokio::sync::Mutex<()>,
}

fn other(e: impl std::fmt::Display) -> ForgeError {
    ForgeError::Other(e.to_string())
}

impl FakeForge {
    /// Opens the fake forge in `<data_dir>/fake-forge`. The first time, the repository is a bare
    /// copy of `source` (a local Git repository) or, with no source, an empty repository with one
    /// commit on `main`. Later runs reuse it and ignore `source`.
    pub async fn open(data_dir: &Path, source: Option<&Path>) -> Result<Self, ForgeError> {
        let dir = data_dir.join("fake-forge");
        let repo = dir.join("repo.git");
        tokio::fs::create_dir_all(&dir).await.map_err(other)?;
        if !tokio::fs::try_exists(repo.join("HEAD"))
            .await
            .map_err(other)?
        {
            match source {
                Some(src) => copy_bare(src, &repo).await?,
                None => create_bare_repo(&repo).await.map_err(other)?,
            }
        }
        let name = source
            .and_then(|s| std::path::absolute(s).ok())
            .and_then(|s| s.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "repo".into());
        let credential = Credential::basic("muster", &crate::random_hex(32)).map_err(other)?;
        Ok(FakeForge {
            upstream: FakeUpstream::new(dir.clone(), credential.clone()),
            dir,
            repo,
            name,
            credential,
            base: OnceLock::new(),
            signed_in: Mutex::new(false),
            lock: tokio::sync::Mutex::new(()),
        })
    }

    /// The bare repository.
    pub fn repo_path(&self) -> &Path {
        &self.repo
    }

    fn base(&self) -> &str {
        self.base
            .get()
            .map_or("http://127.0.0.1:7777", String::as_str)
    }

    async fn next_number(&self) -> Result<u64, ForgeError> {
        let path = self.dir.join("next-pull");
        let n = match tokio::fs::read_to_string(&path).await {
            Ok(s) => s.trim().parse().unwrap_or(1),
            Err(_) => 1,
        };
        tokio::fs::write(&path, format!("{}\n", n + 1))
            .await
            .map_err(other)?;
        Ok(n)
    }
}

/// Runs git with no user config; returns trimmed stdout.
async fn git(dir: Option<&Path>, args: &[&str]) -> Result<String, ForgeError> {
    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.arg("-C").arg(d);
    }
    let out = cmd
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(other)?;
    if !out.status.success() {
        return Err(ForgeError::Other(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `git clone --bare` of a local repository, with `main` pointing at its current branch if it
/// has no `main`, and no link back to the source.
async fn copy_bare(src: &Path, repo: &Path) -> Result<(), ForgeError> {
    let (Some(src_s), Some(repo_s)) = (src.to_str(), repo.to_str()) else {
        return Err(ForgeError::Other("paths must be UTF-8".into()));
    };
    git(None, &["clone", "--bare", "--quiet", src_s, repo_s]).await?;
    if git(
        Some(repo),
        &["rev-parse", "--verify", "-q", "refs/heads/main"],
    )
    .await
    .is_err()
    {
        git(Some(repo), &["update-ref", "refs/heads/main", "HEAD"]).await?;
    }
    git(Some(repo), &["symbolic-ref", "HEAD", "refs/heads/main"]).await?;
    git(Some(repo), &["remote", "remove", "origin"]).await?;
    Ok(())
}

impl Forge for FakeForge {
    fn repository(&self) -> Option<String> {
        let signed_in = *self.signed_in.lock().unwrap_or_else(|e| e.into_inner());
        signed_in.then(|| format!("local/{}", self.name))
    }

    fn serving(&self, base: &str) {
        let _ = self.base.set(base.to_string());
    }

    fn routes(&self) -> axum::Router {
        axum::Router::new().nest(MOUNT, self.upstream.router())
    }

    fn sign_in_url(&self, callback: &str, state: &str) -> String {
        format!("{callback}?state={}", encode(state))
    }

    fn sign_in<'a>(&'a self, _: SignIn<'a>) -> BoxFuture<'a, Result<String, ForgeError>> {
        Box::pin(async move {
            *self.signed_in.lock().unwrap_or_else(|e| e.into_inner()) = true;
            Ok("local".to_string())
        })
    }

    fn upstream(&self, _task: &TaskId) -> Option<Upstream> {
        Some(Upstream {
            url: format!("{}{MOUNT}/repo.git", self.base()),
            credential: self.credential.clone(),
        })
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
            let _guard = self.lock.lock().await;
            let branch = format!("refs/heads/{}", task.branch);
            git(Some(&self.repo), &["rev-parse", "--verify", "-q", &branch])
                .await
                .map_err(|_| ForgeError::Other(format!("{} was not pushed", task.branch)))?;
            let number = self.next_number().await?;
            Ok(PullRequest {
                number,
                url: format!("{}/forge/pulls/{number}", self.base()),
                head: task.branch.clone(),
                merged: false,
            })
        })
    }

    fn merge<'a>(
        &'a self,
        pull_request: &'a PullRequest,
    ) -> BoxFuture<'a, Result<Merged, ForgeError>> {
        Box::pin(async move {
            let _guard = self.lock.lock().await;
            let msg = format!(
                "Merge pull request #{} from {}",
                pull_request.number, pull_request.head
            );
            match merge_into_main(&self.repo, &pull_request.head, &msg).await {
                Ok(_) => Ok(Merged::Done),
                Err(e @ RepoError::Conflict(_)) => Err(ForgeError::Conflict(e.to_string())),
                Err(e) => Err(other(e)),
            }
        })
    }
}
