//! End to end with the fake forge and real `git`: plan, start, clone through the Git proxy,
//! push the task branch (allowed) and main (refused), pull request, merge.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::Arc;
use std::time::Duration;

use muster_broker::{Config, FakeForge};
use muster_proto::SessionId;
use muster_proto::api::{PlanTask, Task, TaskStatus};
use muster_proto::worker::{BrokerMsg, WorkerMsg};

async fn git(dir: &Path, args: &[&str]) -> Output {
    tokio::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "/usr/bin/false")
        .env("GIT_AUTHOR_NAME", "w")
        .env("GIT_AUTHOR_EMAIL", "w@example.invalid")
        .env("GIT_COMMITTER_NAME", "w")
        .env("GIT_COMMITTER_EMAIL", "w@example.invalid")
        .output()
        .await
        .unwrap()
}

async fn ok(dir: &Path, args: &[&str]) -> String {
    let o = git(dir, args).await;
    assert!(
        o.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

async fn fake_broker() -> (common::TestBroker, PathBuf) {
    let dir = common::temp_dir();
    let forge = FakeForge::open(&dir, None).await.unwrap();
    let repo = forge.repo_path().to_path_buf();
    let mut config = Config::new(dir.clone());
    config.forge = Arc::new(forge);
    (common::start_in(dir, config).await, repo)
}

/// Clone `url` into `<dir>/w`, commit `file` on the task branch, return the clone and its head.
async fn clone_and_commit(dir: &Path, url: &str, branch: &str, file: &str) -> (PathBuf, String) {
    std::fs::create_dir_all(dir).unwrap();
    ok(dir, &["clone", "-q", url, "w"]).await;
    let w = dir.join("w");
    ok(&w, &["checkout", "-q", "-b", branch]).await;
    std::fs::write(w.join(file), "hello from the task\n").unwrap();
    ok(&w, &["add", file]).await;
    ok(&w, &["commit", "-q", "-m", "add the file"]).await;
    let head = ok(&w, &["rev-parse", "HEAD"]).await;
    (w, head)
}

async fn task_until(tb: &common::TestBroker, want: impl Fn(&Task) -> bool) -> Task {
    for _ in 0..100 {
        if let Some(t) = tb.snapshot().await.tasks.into_iter().find(&want) {
            return t;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no task reached the wanted state");
}

#[tokio::test]
async fn a_task_runs_to_a_merged_pull_request() {
    let (tb, repo) = fake_broker().await;
    let mut w = tb.pair("alpha").await;

    let plan = tb
        .broker
        .propose_plan(
            "say hello",
            vec![PlanTask {
                title: "Add hello".into(),
                goal: "add hello.txt".into(),
                worker: w.id.clone(),
                reason: "it is free".into(),
                owned_paths: vec!["hello.txt".into()],
            }],
        )
        .await
        .unwrap();
    let (code, _) = tb
        .person("POST", &format!("/api/plans/{}/approve", plan.id), "")
        .await;
    assert_eq!(code, 200);
    let start = match w.next().await {
        BrokerMsg::StartSession(s) => s,
        other => panic!("expected StartSession, got {other:?}"),
    };
    w.send(&WorkerMsg::SessionStarted {
        session: start.session.clone(),
    })
    .await;
    let branch = start.task.branch();

    let tmp = tb.dir.join("worker");
    let (wt, head) = clone_and_commit(&tmp, &start.git_url, &branch, "hello.txt").await;

    // The task's own branch: allowed and forwarded.
    ok(
        &wt,
        &["push", "-q", "origin", &format!("HEAD:refs/heads/{branch}")],
    )
    .await;
    assert_eq!(
        ok(&repo, &["rev-parse", &format!("refs/heads/{branch}")]).await,
        head
    );

    // main: refused with our reason, and main is unchanged.
    let main_before = ok(&repo, &["rev-parse", "refs/heads/main"]).await;
    let o = git(&wt, &["push", "origin", "HEAD:refs/heads/main"]).await;
    assert!(!o.status.success());
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(
        stderr.contains(&format!(
            "only refs/heads/{branch} may be pushed by this task"
        )),
        "{stderr}"
    );
    assert_eq!(
        ok(&repo, &["rev-parse", "refs/heads/main"]).await,
        main_before
    );

    w.send(&WorkerMsg::Pushed {
        session: start.session.clone(),
        head: head.clone(),
        summary: "Adds hello.txt".into(),
    })
    .await;
    let task = task_until(&tb, |t| t.id == start.task && t.status == TaskStatus::Ready).await;
    let pr = task.pull_request.clone().unwrap();
    assert_eq!(pr.head, branch);
    assert!(!pr.merged);
    assert!(pr.url.ends_with(&format!("/forge/pulls/{}", pr.number)));
    let (code, page) = tb
        .person("GET", &format!("/forge/pulls/{}", pr.number), "")
        .await;
    assert_eq!(code, 200);
    assert!(page.contains(&branch), "{page}");

    let (code, body) = tb
        .person("POST", &format!("/api/tasks/{}/merge", start.task), "")
        .await;
    assert_eq!(code, 200, "{body}");
    let merged: Task = serde_json::from_str(&body).unwrap();
    assert_eq!(merged.status, TaskStatus::Merged);
    assert!(merged.pull_request.unwrap().merged);
    // Merged is done: the worker stops the session, and it no longer shows Working.
    loop {
        match w.next().await {
            BrokerMsg::Stop { session } => {
                assert_eq!(session, start.session);
                break;
            }
            _ => continue,
        }
    }
    let snap = tb.snapshot().await;
    let s = snap
        .sessions
        .iter()
        .find(|s| s.id == start.session)
        .unwrap();
    assert_eq!(s.state, muster_proto::api::SessionState::Ended);
    assert_eq!(
        ok(&repo, &["show", "main:hello.txt"]).await,
        "hello from the task"
    );

    // One audit line per push decision, with the rule.
    let audit = tb.audit().await;
    let allowed = audit
        .iter()
        .find(|e| e.action == "git.push.allowed")
        .unwrap();
    assert_eq!(allowed.target, format!("refs/heads/{branch}"));
    assert_eq!(allowed.rule.as_deref(), Some("git.own-branch"));
    assert_eq!(allowed.actor, format!("alpha/{}", start.task));
    let refused = audit
        .iter()
        .find(|e| e.action == "git.push.refused")
        .unwrap();
    assert_eq!(refused.target, "refs/heads/main");
    assert_eq!(refused.rule.as_deref(), Some("git.own-branch"));
    assert_eq!(
        audit
            .iter()
            .filter(|e| e.action.starts_with("git.push."))
            .count(),
        2
    );

    // The task ended: its secret is dead.
    assert_eq!(tb.audited("git.secret.end", &start.task.0).await, 1);
    let o = git(&wt, &["ls-remote", "origin"]).await;
    assert!(!o.status.success());
}

#[tokio::test]
async fn an_own_session_gets_a_git_address_for_its_branch() {
    let (tb, repo) = fake_broker().await;
    let mut w = tb.pair("alpha").await;
    let session = SessionId("s-own1".into());
    w.send(&WorkerMsg::OwnSession {
        session: session.clone(),
        title: "Fix the readme".into(),
        paths: vec!["README.md".into()],
    })
    .await;
    let task = match w.next().await {
        BrokerMsg::OwnSessionTask { session: s, task } => {
            assert_eq!(s, session);
            task
        }
        other => panic!("expected OwnSessionTask, got {other:?}"),
    };
    let git_url = match w.next().await {
        BrokerMsg::OwnSessionGit {
            session: s,
            git_url,
        } => {
            assert_eq!(s, session);
            git_url
        }
        other => panic!("expected OwnSessionGit, got {other:?}"),
    };
    assert!(git_url.starts_with(&format!("http://127.0.0.1:{}/git/", tb.port)));

    let branch = task.branch();
    let (wt, head) = clone_and_commit(&tb.dir.join("own"), &git_url, &branch, "README.md").await;
    ok(
        &wt,
        &["push", "-q", "origin", &format!("HEAD:refs/heads/{branch}")],
    )
    .await;
    assert_eq!(
        ok(&repo, &["rev-parse", &format!("refs/heads/{branch}")]).await,
        head
    );
    // Another task's branch is still refused.
    let o = git(&wt, &["push", "origin", "HEAD:refs/heads/muster/t-other"]).await;
    assert!(!o.status.success());
}

#[tokio::test]
async fn a_secret_works_only_while_its_worker_is_connected() {
    let (tb, _repo) = fake_broker().await;
    let mut w = tb.pair("alpha").await;
    w.send(&WorkerMsg::OwnSession {
        session: SessionId("s-own2".into()),
        title: "x".into(),
        paths: vec!["x".into()],
    })
    .await;
    let _task = w.next().await;
    let BrokerMsg::OwnSessionGit { git_url, .. } = w.next().await else {
        panic!("expected OwnSessionGit");
    };
    let dir = tb.dir.join("c");
    std::fs::create_dir_all(&dir).unwrap();
    ok(&dir, &["ls-remote", &git_url]).await;
    drop(w);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!git(&dir, &["ls-remote", &git_url]).await.status.success());
}

/// A task whose pull request is open or merged keeps that status when its session ends later
/// (the person closed the worker's tab) or its worker disconnects.
#[tokio::test]
async fn ready_and_merged_survive_a_later_session_end() {
    let (tb, _repo) = fake_broker().await;
    let mut w = tb.pair("alpha").await;
    let plan = tb
        .broker
        .propose_plan(
            "say hello",
            vec![PlanTask {
                title: "Add hello".into(),
                goal: "add hello.txt".into(),
                worker: w.id.clone(),
                reason: "it is free".into(),
                owned_paths: vec!["hello.txt".into()],
            }],
        )
        .await
        .unwrap();
    let (code, _) = tb
        .person("POST", &format!("/api/plans/{}/approve", plan.id), "")
        .await;
    assert_eq!(code, 200);
    let start = match w.next().await {
        BrokerMsg::StartSession(s) => s,
        other => panic!("expected StartSession, got {other:?}"),
    };
    let session = start.session.clone();
    w.send(&WorkerMsg::SessionStarted {
        session: session.clone(),
    })
    .await;
    let task = task_until(&tb, |t| t.status == TaskStatus::Working).await;
    let (_, head) = clone_and_commit(
        &tb.dir.join("worker"),
        &start.git_url,
        &task.branch,
        "hello.txt",
    )
    .await;
    let wt = tb.dir.join("worker").join("w");
    ok(
        &wt,
        &[
            "push",
            "-q",
            "origin",
            &format!("HEAD:refs/heads/{}", task.branch),
        ],
    )
    .await;
    w.send(&WorkerMsg::Pushed {
        session: session.clone(),
        head,
        summary: "Adds hello.txt".into(),
    })
    .await;
    task_until(&tb, |t| t.id == task.id && t.status == TaskStatus::Ready).await;

    // The tab closes: the session ends as stopped. The task stays ready.
    w.send(&WorkerMsg::SessionEnded {
        session: session.clone(),
        outcome: muster_proto::worker::Outcome::Stopped,
    })
    .await;
    for _ in 0..50 {
        if tb.audited("session.end", &session.0).await == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let end = tb
        .audit()
        .await
        .into_iter()
        .find(|e| e.action == "session.end")
        .unwrap();
    assert_eq!(
        end.detail.as_deref(),
        Some(format!("task={} approvals=0", task.id).as_str())
    );
    let t = tb
        .snapshot()
        .await
        .tasks
        .into_iter()
        .find(|t| t.id == task.id)
        .unwrap();
    assert_eq!(t.status, TaskStatus::Ready);

    let (code, _) = tb
        .person("POST", &format!("/api/tasks/{}/merge", task.id), "")
        .await;
    assert_eq!(code, 200);
    // A rebind and a disconnect after the merge leave it merged.
    w.send(&WorkerMsg::SessionStarted {
        session: session.clone(),
    })
    .await;
    drop(w);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let t = tb
        .snapshot()
        .await
        .tasks
        .into_iter()
        .find(|t| t.id == task.id)
        .unwrap();
    assert_eq!(t.status, TaskStatus::Merged);
}
