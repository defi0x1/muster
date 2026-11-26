//! Git on the worker: one clone per folder, one worktree per task, push through the proxy.
//!
//! The clone and push URL carries a per-task secret (ADR-019), so it is never stored or shown: the
//! clone has no remote, fetch and push name `muster-origin`, which the environment rewrites to the
//! URL (never in argv, `ps` or a reflog message), no reflog is written, and FETCH_HEAD is not
//! written either.

use std::path::Path;

use tokio::process::Command;

use crate::error::{Error, Result};

/// Run git in `dir`; returns stdout. The URL secret never goes in an error message.
pub async fn git(dir: &Path, args: &[&str]) -> Result<String> {
    git_env(dir, args, &[]).await
}

/// The name fetch and push use for the secret URL.
const ORIGIN: &str = "muster-origin";

/// Run git with `muster-origin` rewritten to `url` through environment config
/// (`url.<url>.insteadOf`), and with no reflog, so the URL is in neither argv nor `.git`.
async fn git_url(dir: &Path, url: &str, args: &[&str]) -> Result<String> {
    let mut all = vec!["-c", "core.logAllRefUpdates=false"];
    all.extend_from_slice(args);
    let key = format!("url.{url}.insteadOf");
    git_env(
        dir,
        &all,
        &[
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", &key),
            ("GIT_CONFIG_VALUE_0", ORIGIN),
        ],
    )
    .await
}

async fn git_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(env.iter().copied())
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .await?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(Error::Git {
            args: redact(&args.join(" ")),
            stderr: redact(String::from_utf8_lossy(&out.stderr).trim()),
        })
    }
}

/// Hide `/git/<secret>/` path parts and userinfo in URLs.
pub fn redact(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            if let Some(i) = w.find("/git/") {
                let rest = &w[i + 5..];
                let end = rest.find('/').unwrap_or(rest.len());
                format!("{}/git/***{}", &w[..i], &rest[end..])
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Make the clone if needed and fetch every branch from `url` into `refs/remotes/origin/*`
/// (the base and the other tasks' branches, which reviewers and testers read).
pub async fn ensure_repo(repo: &Path, url: &str) -> Result<()> {
    if !repo.join(".git").exists() {
        std::fs::create_dir_all(repo)?;
        git(repo, &["init", "--quiet"]).await?;
    }
    fetch_heads(repo, url).await
}

/// Fetch every branch from `url` into `refs/remotes/origin/*`. The URL is passed through the
/// environment only: never in argv, the config, a reflog or FETCH_HEAD.
pub async fn fetch_heads(repo: &Path, url: &str) -> Result<()> {
    git_url(
        repo,
        url,
        &[
            "fetch",
            "--quiet",
            "--no-write-fetch-head",
            ORIGIN,
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    )
    .await?;
    Ok(())
}

/// `git worktree add <wt> -b <branch> origin/<base>`; reuses an existing branch, or a worktree
/// that `repo` itself registered. Anything else already at `wt` (a planted `.git` file, a symlink)
/// is refused.
pub async fn add_worktree(repo: &Path, wt: &Path, branch: &str, start: &str) -> Result<()> {
    if wt.symlink_metadata().is_ok() {
        let listed = git(repo, &["worktree", "list", "--porcelain"]).await?;
        let canon = wt.canonicalize()?;
        let ours = !wt.symlink_metadata()?.file_type().is_symlink()
            && listed
                .lines()
                .filter_map(|l| l.strip_prefix("worktree "))
                .any(|p| Path::new(p).canonicalize().is_ok_and(|p| p == canon));
        if ours {
            return Ok(());
        }
        return Err(Error::Git {
            args: "worktree add".into(),
            stderr: format!("{} exists and is not a worktree of the clone", wt.display()),
        });
    }
    let wt_s = wt.to_string_lossy();
    let exists = git(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .await
    .is_ok();
    if exists {
        git(repo, &["worktree", "add", "--quiet", &wt_s, branch]).await?;
    } else {
        git(
            repo,
            &["worktree", "add", "--quiet", &wt_s, "-b", branch, start],
        )
        .await?;
    }
    Ok(())
}

/// The first `origin/*` branch in the clone, preferring main, for sessions with no task yet.
pub async fn default_base(repo: &Path) -> Option<String> {
    let out = git(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname:lstrip=3)",
            "refs/remotes/origin",
        ],
    )
    .await
    .ok()?;
    let all: Vec<&str> = out.lines().collect();
    ["main", "master"]
        .iter()
        .find(|b| all.contains(b))
        .map(|b| b.to_string())
        .or_else(|| all.first().map(|b| b.to_string()))
}

pub enum Finish {
    /// Nothing changed since the last push.
    Nothing,
    /// Committed (if needed) and pushed this head.
    Pushed { head: String },
    /// Committed locally, but the push failed; the text says why.
    Refused { reason: String },
}

/// Commit everything with `title` and push HEAD to `refs/heads/<branch>` at `url`.
/// `last_pushed` is the head pushed before, so a turn with no new work pushes nothing.
pub async fn commit_and_push(
    wt: &Path,
    title: &str,
    url: Option<&str>,
    branch: &str,
    last_pushed: Option<&str>,
) -> Result<Finish> {
    let dirty = !git(wt, &["status", "--porcelain"]).await?.is_empty();
    if dirty {
        git(wt, &["add", "-A"]).await?;
        let has_identity = git(wt, &["config", "user.email"]).await.is_ok();
        let msg = if title.trim().is_empty() {
            "muster: work in progress"
        } else {
            title
        };
        let mut args = vec![];
        if !has_identity {
            args.extend([
                "-c",
                "user.name=Muster",
                "-c",
                "user.email=muster@localhost",
            ]);
        }
        // No hooks (a global core.hooksPath could add a trailer) and only our message: the
        // commit carries the person's git identity and no Co-Authored-By.
        args.extend([
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--quiet",
            "--no-verify",
            "--cleanup=strip",
            "-m",
            msg,
        ]);
        git(wt, &args).await?;
    }
    let head = git(wt, &["rev-parse", "HEAD"]).await?;
    if last_pushed == Some(head.as_str()) {
        return Ok(Finish::Nothing);
    }
    // New commits relative to the start point? A fresh worktree with no work pushes nothing.
    let upstream_has = git(wt, &["branch", "-r", "--contains", &head])
        .await
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    if upstream_has {
        return Ok(Finish::Nothing);
    }
    let Some(url) = url else {
        return Ok(Finish::Refused {
            reason: "No push address for this session yet; the work is committed locally.".into(),
        });
    };
    let refspec = format!("HEAD:refs/heads/{branch}");
    match git_url(wt, url, &["push", "--quiet", ORIGIN, &refspec]).await {
        Ok(_) => Ok(Finish::Pushed { head }),
        Err(Error::Git { stderr, .. }) => Ok(Finish::Refused {
            reason: format!("Push refused: {stderr}"),
        }),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secret() {
        assert_eq!(
            redact("push http://127.0.0.1:7777/git/abc123/repo.git HEAD"),
            "push http://127.0.0.1:7777/git/***/repo.git HEAD"
        );
    }
}
