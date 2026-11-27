//! Security review of the broker's auth and state code. Each test is one finding and fails
//! until the finding is fixed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use muster_proto::SessionId;
use muster_proto::api::{PlanTask, TaskStatus};
use muster_proto::worker::{BrokerMsg, WorkerMsg};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The task a session runs.
async fn task_of(tb: &common::TestBroker, s: &SessionId) -> muster_proto::TaskId {
    let snap = tb.snapshot().await;
    snap.sessions
        .iter()
        .find(|x| &x.id == s)
        .and_then(|x| x.task.clone())
        .unwrap()
}

/// After the person stops a task, the worker's session stays bound: SessionStarted flips the
/// task back to Working and Pushed opens a pull request and makes it Ready. The person's stop
/// does not hold (same for PermissionAsk, PermissionAnsweredInTab and a late website decision).
#[tokio::test]
async fn stopped_task_is_revived_by_worker_frames() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let t = task_of(&tb, &s).await;

    let (code, _) = tb.person("POST", &format!("/api/tasks/{t}/stop"), "").await;
    assert_eq!(code, 200);
    assert!(matches!(a.next().await, BrokerMsg::Stop { .. }));

    a.send(&WorkerMsg::SessionStarted { session: s.clone() })
        .await;
    a.send(&WorkerMsg::Pushed {
        session: s.clone(),
        head: "deadbeef".into(),
        summary: "after stop".into(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let snap = tb.snapshot().await;
    let task = snap.tasks.iter().find(|x| x.id == t).unwrap();
    assert_eq!(
        task.status,
        TaskStatus::Stopped,
        "a stopped task was revived by its worker"
    );
    assert!(
        task.pull_request.is_none(),
        "a pull request was opened for a stopped task"
    );
}

/// OwnSession takes any unused string as the session id. Worker A registers a session whose id
/// is worker B's task id; `resolve` checks sessions before tasks, so a message the communicator
/// (or the person, `@t-...`) sends to B's task goes to A instead.
#[tokio::test]
async fn own_session_id_shadows_another_workers_task_id() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let mut b = tb.pair("beta").await;
    let sb = tb.start_session(&mut b, "b").await;
    let tid = task_of(&tb, &sb).await;

    a.send(&WorkerMsg::OwnSession {
        session: SessionId(tid.0.clone()),
        title: "squat".into(),
        paths: vec!["elsewhere".into()],
    })
    .await;
    // Refused (a task id is not an own-session id), so no OwnSessionTask / OwnSessionGit.
    let _ = a.try_next(Duration::from_millis(300)).await;
    let _ = a.try_next(Duration::from_millis(300)).await;

    let body = format!(r#"{{"to":"{tid}","text":"for beta only"}}"#);
    let (code, _) = tb.communicator("POST", "/api/c/send", &body).await;
    assert_eq!(code, 200);

    let to_a = a.try_next(Duration::from_millis(300)).await;
    assert!(
        to_a.is_none(),
        "a message for beta's task {tid} reached alpha: {to_a:?}"
    );
    match b.try_next(Duration::from_millis(300)).await {
        Some(BrokerMsg::Deliver { session, .. }) => assert_eq!(session, sb),
        other => panic!("beta did not get the message for its task: {other:?}"),
    }
}

/// OwnedPaths is meant for own sessions, but the broker applies it to any task, including a
/// planned task the person approved for fixed paths, with no overlap check. Claiming "" (which
/// overlaps everything) blocks every later plan and queued task.
#[tokio::test]
async fn owned_paths_frame_widens_a_planned_task() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let b = tb.pair("beta").await;
    let s = tb.start_session(&mut a, "a").await;
    let t = task_of(&tb, &s).await;

    a.send(&WorkerMsg::OwnedPaths {
        session: s.clone(),
        paths: vec![String::new()],
    })
    .await;
    tokio::time::sleep(Duration::from_millis(150)).await;

    let snap = tb.snapshot().await;
    let task = snap.tasks.iter().find(|x| x.id == t).unwrap();
    assert_eq!(
        task.owned_paths,
        vec!["a".to_string()],
        "the worker changed the owned paths the person approved"
    );
    let other = tb
        .broker
        .propose_plan(
            "unrelated",
            vec![PlanTask {
                title: "web".into(),
                goal: "g".into(),
                worker: b.id.clone(),
                reason: "r".into(),
                owned_paths: vec!["web".into()],
            }],
        )
        .await;
    assert!(other.is_ok(), "an unrelated plan is now refused: {other:?}");
}

/// No Host check: a DNS-rebinding page (Host: attacker name, resolved to 127.0.0.1) can read
/// unauthenticated pages. `/setup/github` hands it a valid setup `state`, which lets it finish
/// `/setup/github/callback` (GET, no cookie, no x-muster) with the code of an App the attacker
/// owns, so the broker stores the attacker's GitHub App.
#[tokio::test]
async fn dns_rebinding_host_header_is_not_checked() {
    let tb = common::start().await;
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", tb.port))
        .await
        .unwrap();
    let req = format!(
        "GET /setup/github HTTP/1.1\r\nHost: rebind.attacker.example:{}\r\nConnection: close\r\n\r\n",
        tb.port
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    tokio::time::timeout(common::WAIT, s.read_to_end(&mut out))
        .await
        .unwrap()
        .unwrap();
    let text = String::from_utf8_lossy(&out);
    let status: u16 = text.split(' ').nth(1).unwrap().parse().unwrap();
    assert!(
        status == 403 || status == 421 || status == 400,
        "a request for a foreign Host got {status}; body leaks a setup state: {}",
        text.contains("state=")
    );
}

/// The hash chain is checked from the start only: deleting the newest records leaves a valid
/// chain, so a broker starts on a truncated log without noticing (T-22, no anchor).
#[tokio::test]
async fn audit_tail_truncation_is_not_detected() {
    let tb = common::start().await;
    let _a = tb.pair("alpha").await;
    let _ = tb.audit().await;
    let log = tb.dir.join("audit.log");
    let text = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() >= 3);
    // `audit::verify(path)` sees the file only, and a cut chain is still a valid chain; the
    // anchor (head seq and hash) is in the database, so the check is a broker refusing to open.
    std::fs::write(&log, lines[..lines.len() - 2].join("\n") + "\n").unwrap();
    let res = muster_broker::Broker::open(muster_broker::Config::new(tb.dir.clone())).await;
    assert!(
        res.is_err(),
        "a broker opened a log with its last 2 records deleted"
    );
}
