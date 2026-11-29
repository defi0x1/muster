//! The browser API: policy (T-04), CSRF header, Origin checks, approvals, messages, screens.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use muster_proto::api::{Approval, ApprovalState, Message, PlanTask};
use muster_proto::worker::{BrokerMsg, WorkerMsg};
use muster_proto::{ApprovalId, SessionId};
use tokio_tungstenite::tungstenite::Message as Ws;

#[tokio::test]
async fn communicator_gets_403_on_decisions() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let plan = tb
        .broker
        .propose_plan(
            "p",
            vec![PlanTask {
                title: "t".into(),
                goal: "g".into(),
                worker: a.id.clone(),
                reason: "r".into(),
                owned_paths: vec!["z".into()],
            }],
        )
        .await
        .unwrap();
    let settings = r#"{"role":null,"context":null,"agent_login":"own"}"#;
    let task = tb.snapshot().await.tasks[0].id.clone();
    let denied = [
        ("POST", format!("/api/plans/{}/approve", plan.id), ""),
        ("POST", format!("/api/plans/{}/reject", plan.id), ""),
        (
            "POST",
            "/api/approvals/ap-1".to_string(),
            r#"{"allow":true}"#,
        ),
        (
            "POST",
            "/api/approvals/ap-1".to_string(),
            r#"{"allow":false}"#,
        ),
        (
            "POST",
            format!("/api/sessions/{s}/control"),
            r#"{"take":true}"#,
        ),
        ("PUT", format!("/api/workers/{}/settings", a.id), settings),
        ("POST", "/api/pairings/p-1/confirm".to_string(), ""),
        ("POST", format!("/api/tasks/{task}/merge"), ""),
    ];
    for (method, path, body) in &denied {
        let (code, _) = tb.communicator(method, path, body).await;
        assert_eq!(code, 403, "{method} {path}");
    }
    let audited = tb.audit().await;
    let denials: Vec<_> = audited
        .iter()
        .filter(|e| e.action == "api.denied")
        .collect();
    assert_eq!(denials.len(), denied.len());
    assert!(
        denials
            .iter()
            .all(|e| e.actor == "communicator"
                && e.rule.as_deref() == Some("communicator.tools-only"))
    );

    // Its token works on its own tools only (`/api/c/...`), not on the person's routes.
    assert_eq!(tb.communicator("GET", "/api/snapshot", "").await.0, 403);
    assert_eq!(tb.communicator("GET", "/api/c/tasks", "").await.0, 200);
    // The plan is untouched.
    let snap = tb.snapshot().await;
    assert_eq!(
        snap.plans.iter().find(|p| p.id == plan.id).unwrap().state,
        muster_proto::api::PlanState::Proposed
    );
}

#[tokio::test]
async fn non_get_needs_the_x_muster_header_and_api_needs_sign_in() {
    let tb = common::start().await;
    let cookie = tb.cookie.clone();
    let (code, _, _) = tb
        .http(
            "POST",
            "/api/say",
            &[("cookie", &cookie)],
            r#"{"text":"hi"}"#,
        )
        .await;
    assert_eq!(code, 403);
    let (code, _, _) = tb.http("GET", "/api/snapshot", &[], "").await;
    assert_eq!(code, 401);
    let (code, _, body) = tb.http("GET", "/api/me", &[], "").await;
    assert_eq!(code, 200);
    assert!(body.contains(r#""signed_in":false"#));
    let (code, _, body) = tb.http("GET", "/api/me", &[("cookie", &cookie)], "").await;
    assert_eq!(code, 200);
    assert!(body.contains(r#""signed_in":true"#));
    // The stub forge is not GitHub: the website says "Open pull request".
    assert!(body.contains(r#""forge":"fake""#), "{body}");
}

#[tokio::test]
async fn websocket_upgrades_check_origin() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let path = format!("/api/sessions/{s}/screen");
    assert!(
        common::browser_ws(&tb, &path, "http://evil.example")
            .await
            .is_err()
    );
    assert!(
        common::browser_ws(&tb, &path, &common::own_origin(&tb))
            .await
            .is_ok()
    );
    // A browser page from elsewhere cannot open the worker socket either.
    assert!(
        common::browser_ws(&tb, "/worker", "http://evil.example")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn screen_is_relayed_and_input_needs_control() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let mut view = common::browser_ws(
        &tb,
        &format!("/api/sessions/{s}/screen"),
        &common::own_origin(&tb),
    )
    .await
    .unwrap();
    assert!(matches!(a.next().await, BrokerMsg::Snapshot { session } if session == s));

    a.send(&WorkerMsg::Screen {
        session: s.clone(),
        data: "aGVsbG8=".into(),
    })
    .await;
    match tokio::time::timeout(common::WAIT, view.next())
        .await
        .unwrap()
    {
        Some(Ok(Ws::Binary(b))) => assert_eq!(&b[..], b"hello"),
        other => panic!("{other:?}"),
    }

    // Not controlled: typing goes nowhere.
    view.send(Ws::Binary(b"ls\n".to_vec().into()))
        .await
        .unwrap();
    assert!(a.try_next(Duration::from_millis(200)).await.is_none());

    let (code, _) = tb
        .person(
            "POST",
            &format!("/api/sessions/{s}/control"),
            r#"{"take":true}"#,
        )
        .await;
    assert_eq!(code, 200);
    view.send(Ws::Binary(b"ls\n".to_vec().into()))
        .await
        .unwrap();
    match a.next().await {
        BrokerMsg::Input { session, data } => {
            assert_eq!(session, s);
            assert_eq!(data, "bHMK");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(tb.audited("session.control.take", &s.0).await, 1);
}

async fn ask(tb: &common::TestBroker, a: &mut common::FakeWorker, s: &SessionId) -> ApprovalId {
    let id = ApprovalId("ap-1".into());
    a.send(&WorkerMsg::PermissionAsk {
        session: s.clone(),
        approval: id.clone(),
        tool: "Bash".into(),
        summary: "npm install".into(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(tb.snapshot().await.approvals[0].state, ApprovalState::Open);
    id
}

#[tokio::test]
async fn website_decision_after_the_tab_answered_is_409() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let id = ask(&tb, &mut a, &s).await;
    a.send(&WorkerMsg::PermissionAnsweredInTab {
        session: s.clone(),
        approval: id.clone(),
        allowed: false,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (code, _) = tb
        .person("POST", &format!("/api/approvals/{id}"), r#"{"allow":true}"#)
        .await;
    assert_eq!(code, 409);
    let a0 = &tb.snapshot().await.approvals[0];
    assert_eq!(a0.state, ApprovalState::Denied);
    assert_eq!(a0.decided_in.as_deref(), Some("tab"));
    assert_eq!(tb.audited("approval.late_answer", &id.0).await, 1);
}

#[tokio::test]
async fn tab_answer_after_the_website_decided_is_ignored() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let id = ask(&tb, &mut a, &s).await;
    let (code, body) = tb
        .person("POST", &format!("/api/approvals/{id}"), r#"{"allow":true}"#)
        .await;
    assert_eq!(code, 200);
    assert_eq!(
        serde_json::from_str::<Approval>(&body).unwrap().state,
        ApprovalState::Approved
    );
    assert!(matches!(
        a.next().await,
        BrokerMsg::Decide { allow: true, .. }
    ));
    a.send(&WorkerMsg::PermissionAnsweredInTab {
        session: s.clone(),
        approval: id.clone(),
        allowed: false,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let a0 = &tb.snapshot().await.approvals[0];
    assert_eq!(a0.state, ApprovalState::Approved);
    assert_eq!(a0.decided_in.as_deref(), Some("website"));
    assert_eq!(tb.audited("approval.late_answer", &id.0).await, 1);
}

#[tokio::test]
async fn message_to_an_offline_worker_is_queued_until_it_returns() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    let key = a.key.clone();
    let id = a.id.clone();
    drop(a);
    tokio::time::sleep(Duration::from_millis(100)).await;

    let (code, body) = tb
        .person("POST", "/api/say", r#"{"text":"@alpha are you there?"}"#)
        .await;
    assert_eq!(code, 200);
    let msg: Message = serde_json::from_str(&body).unwrap();
    assert!(msg.queued);
    assert_eq!(msg.from, "You");
    assert_eq!(msg.to, "alpha");

    let mut a = common::FakeWorker::connect(tb.port, key, "alpha").await;
    assert!(matches!(a.handshake().await, BrokerMsg::Welcome { .. }));
    a.id = id;
    a.send(&WorkerMsg::SessionStarted { session: s.clone() })
        .await;
    match a.next().await {
        BrokerMsg::Deliver {
            session,
            from,
            text,
        } => {
            assert_eq!(session, s);
            assert_eq!(from, "You");
            assert_eq!(text, "are you there?");
        }
        other => panic!("{other:?}"),
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!tb.snapshot().await.messages.iter().any(|m| m.queued));
}

#[tokio::test]
async fn message_to_an_idle_online_worker_starts_a_short_session() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;

    let (code, body) = tb
        .person("POST", "/api/say", r#"{"text":"@alpha please review"}"#)
        .await;
    assert_eq!(code, 200);
    assert!(serde_json::from_str::<Message>(&body).unwrap().queued);

    let start = match a.next().await {
        BrokerMsg::StartSession(start) => start,
        other => panic!("{other:?}"),
    };
    assert!(start.owned_paths.is_empty());
    a.send(&WorkerMsg::SessionStarted {
        session: start.session.clone(),
    })
    .await;
    match a.next().await {
        BrokerMsg::Deliver { session, text, .. } => {
            assert_eq!(session, start.session);
            assert_eq!(text, "please review");
        }
        other => panic!("{other:?}"),
    }

    // A second message while that session lives goes straight to it, no second task.
    tb.person("POST", "/api/say", r#"{"text":"@alpha and this"}"#)
        .await;
    assert!(matches!(a.next().await, BrokerMsg::Deliver { .. }));
    assert_eq!(tb.snapshot().await.tasks.len(), 1);
}

#[tokio::test]
async fn peer_say_is_relayed_and_audited_with_the_rule() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let mut b = tb.pair("beta").await;
    let sa = tb.start_session(&mut a, "a").await;
    let sb = tb.start_session(&mut b, "b").await;
    a.send(&WorkerMsg::Say {
        session: sa,
        to: sb.0.clone(),
        text: "please review".into(),
    })
    .await;
    assert!(matches!(b.next().await, BrokerMsg::Deliver { text, .. } if text == "please review"));
    let audit = tb.audit().await;
    let line = audit.iter().find(|e| e.action == "peer.say").unwrap();
    assert!(line.actor.starts_with("alpha/"));
    assert_eq!(line.rule.as_deref(), Some("peer.own-workers-open"));
    assert_eq!(line.route, "passes through");
}

/// A session finds the other workers, including one paired after it started.
#[tokio::test]
async fn a_session_lists_the_workers_and_sees_a_newly_paired_one() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let sa = tb.start_session(&mut a, "a").await;
    // A context is only for the worker's own sessions (ADR-023): it is not listed.
    let settings = r#"{"role":"reviewer","context":"secret-context-text","agent_login":"own"}"#;
    let (code, _) = tb
        .person(
            "PUT",
            &format!("/api/workers/{}/settings", a.id.0),
            settings,
        )
        .await;
    assert_eq!(code, 200);

    let names = |text: &str| -> Vec<(String, bool)> {
        let body = text
            .strip_prefix("<workers>\n")
            .and_then(|t| t.strip_suffix("\n</workers>"))
            .unwrap()
            .replace("&quot;", "\"");
        let list: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
        let mut v: Vec<_> = list
            .iter()
            .map(|w| {
                (
                    w["name"].as_str().unwrap().to_string(),
                    w["you"].as_bool().unwrap(),
                )
            })
            .collect();
        v.sort();
        v
    };
    let ask = async |a: &mut common::FakeWorker| {
        a.send(&WorkerMsg::ListWorkers {
            session: sa.clone(),
            id: 7,
        })
        .await;
        match a.next().await {
            BrokerMsg::Workers {
                session,
                id,
                ok,
                text,
            } => {
                assert_eq!((session, id), (sa.clone(), 7));
                assert!(!text.contains("secret-context-text"), "{text}");
                assert!(text.contains("reviewer"), "{text}");
                assert!(ok, "{text}");
                text
            }
            other => panic!("{other:?}"),
        }
    };

    assert_eq!(names(&ask(&mut a).await), [("alpha".to_string(), true)]);
    let _b = tb.pair("beta").await;
    assert_eq!(
        names(&ask(&mut a).await),
        [("alpha".to_string(), true), ("beta".to_string(), false)]
    );

    let audit = tb.audit().await;
    let line = audit
        .iter()
        .find(|e| e.action == "peer.list_workers")
        .unwrap();
    assert!(line.actor.starts_with("alpha/"));
    assert_eq!(line.rule.as_deref(), Some("peer.own-workers-open"));
}

#[tokio::test]
async fn chat_without_at_goes_to_the_communicator() {
    let tb = common::start().await;
    let (code, _) = tb.person("POST", "/api/say", r#"{"text":"hello"}"#).await;
    assert_eq!(code, 200);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let snap = tb.snapshot().await;
    assert!(
        snap.messages
            .iter()
            .any(|m| m.from == "communicator" && m.text == "The communicator is not running yet")
    );
}

#[tokio::test]
async fn spa_fallback_git_proxy_and_unknown_api() {
    let tb = common::start().await;
    let (code, head, _) = tb.http("GET", "/tasks/t-1", &[], "").await;
    assert_eq!(code, 200);
    assert!(head.to_ascii_lowercase().contains("text/html"));
    // The Git proxy answers an unknown secret with 403.
    let (code, _, _) = tb
        .http(
            "GET",
            "/git/abc/repo.git/info/refs?service=git-upload-pack",
            &[],
            "",
        )
        .await;
    assert_eq!(code, 403);
    let cookie = tb.cookie.clone();
    let (code, _, _) = tb
        .http("GET", "/api/nope", &[("cookie", &cookie)], "")
        .await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn approvals_asked_are_counted_per_task_in_the_audit() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    for n in 1..=2 {
        a.send(&WorkerMsg::PermissionAsk {
            session: s.clone(),
            approval: ApprovalId(format!("ap-{n}")),
            tool: "Bash".into(),
            summary: "npm install".into(),
        })
        .await;
    }
    a.send(&WorkerMsg::SessionEnded {
        session: s.clone(),
        outcome: muster_proto::worker::Outcome::Failed,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let task = tb.snapshot().await.tasks[0].id.clone();
    let audit = tb.audit().await;
    let asks: Vec<_> = audit
        .iter()
        .filter(|e| e.action == "approval.ask")
        .map(|e| e.detail.clone().unwrap())
        .collect();
    assert_eq!(
        asks,
        [
            format!("task={task} approvals=1"),
            format!("task={task} approvals=2")
        ]
    );
    let end = audit.iter().find(|e| e.action == "session.end").unwrap();
    assert_eq!(
        end.detail.as_deref(),
        Some(format!("task={task} approvals=2").as_str())
    );
}

#[tokio::test]
async fn health_answers_without_sign_in_with_counts_only() {
    let tb = common::start().await;
    let _a = tb.pair("alpha").await;
    let (code, _, body) = tb.http("GET", "/api/health", &[], "").await;
    assert_eq!(code, 200);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v, serde_json::json!({ "ok": true, "workers": 1 }));
}

#[tokio::test]
async fn retry_starts_a_failed_task_again_on_a_new_branch() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "src").await;
    let first = tb.snapshot().await.tasks[0].clone();

    // Not while it works.
    let (code, _) = tb
        .person("POST", &format!("/api/tasks/{}/retry", first.id), "")
        .await;
    assert_eq!(code, 409);

    a.send(&WorkerMsg::SessionEnded {
        session: s,
        outcome: muster_proto::worker::Outcome::Failed,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (code, body) = tb
        .person("POST", &format!("/api/tasks/{}/retry", first.id), "")
        .await;
    assert_eq!(code, 200, "{body}");
    let second: muster_proto::api::Task = serde_json::from_str(&body).unwrap();
    assert_eq!(second.id.0, format!("{}-2", first.id));
    assert_eq!(second.branch, format!("muster/{}-2", first.id));
    assert_eq!(
        (
            second.goal.clone(),
            second.plan.clone(),
            second.owned_paths.clone()
        ),
        (
            first.goal.clone(),
            first.plan.clone(),
            first.owned_paths.clone()
        )
    );
    match a.next().await {
        BrokerMsg::StartSession(start) => assert_eq!(start.task, second.id),
        other => panic!("{other:?}"),
    }
    let audit = tb.audit().await;
    let retry = audit.iter().find(|e| e.action == "task.retry").unwrap();
    assert_eq!(retry.target, first.id.0);
    assert_eq!(
        retry.detail.as_deref(),
        Some(&*format!("new={}", second.id))
    );

    // The old task is still failed; a second retry of it is attempt 3.
    let snap = tb.snapshot().await;
    let old = snap.tasks.iter().find(|t| t.id == first.id).unwrap();
    assert_eq!(old.status, muster_proto::api::TaskStatus::Failed);
    let (_, body) = tb
        .person("POST", &format!("/api/tasks/{}/retry", first.id), "")
        .await;
    let third: muster_proto::api::Task = serde_json::from_str(&body).unwrap();
    assert_eq!(third.id.0, format!("{}-3", first.id));
}

#[tokio::test]
async fn pause_holds_across_a_reconnect_until_resume() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "src").await;
    let t = tb.snapshot().await.tasks[0].id.clone();
    let status = |snap: muster_proto::api::Snapshot| snap.tasks[0].status;
    use muster_proto::api::TaskStatus;

    let (code, _) = tb
        .person("POST", &format!("/api/tasks/{t}/resume"), "")
        .await;
    assert_eq!(code, 409, "nothing to resume yet");
    let (code, _) = tb
        .person("POST", &format!("/api/tasks/{t}/pause"), "")
        .await;
    assert_eq!(code, 200);
    assert!(matches!(a.next().await, BrokerMsg::Pause { session } if session == s));
    assert_eq!(status(tb.snapshot().await), TaskStatus::Paused);

    // The worker drops and comes back: a pause by the person holds.
    let a = tb.reconnect(a).await;
    let mut a = a;
    a.send(&WorkerMsg::SessionStarted { session: s.clone() })
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(status(tb.snapshot().await), TaskStatus::Paused);

    let (code, _) = tb
        .person("POST", &format!("/api/tasks/{t}/resume"), "")
        .await;
    assert_eq!(code, 200);
    assert!(matches!(a.next().await, BrokerMsg::Resume { session } if session == s));
    assert_eq!(status(tb.snapshot().await), TaskStatus::Working);
    assert_eq!(tb.audited("task.pause", &t.0).await, 1);
    assert_eq!(tb.audited("task.resume", &t.0).await, 1);
}

#[tokio::test]
async fn audit_for_one_task_has_its_sessions_and_approvals_only() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let mut b = tb.pair("beta").await;
    let sa = tb.start_session(&mut a, "a").await;
    let _sb = tb.start_session(&mut b, "b").await;
    let snap = tb.snapshot().await;
    let ta = snap
        .tasks
        .iter()
        .find(|t| t.owned_paths == ["a"])
        .unwrap()
        .id
        .clone();
    let tb_id = snap
        .tasks
        .iter()
        .find(|t| t.owned_paths == ["b"])
        .unwrap()
        .id
        .clone();
    a.send(&WorkerMsg::PermissionAsk {
        session: sa.clone(),
        approval: ApprovalId("ap-1".into()),
        tool: "Bash".into(),
        summary: "ls".into(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    tb.person("POST", &format!("/api/tasks/{ta}/stop"), "")
        .await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (code, body) = tb.person("GET", &format!("/api/audit?task={ta}"), "").await;
    assert_eq!(code, 200);
    let events: Vec<muster_proto::api::AuditEvent> = serde_json::from_str(&body).unwrap();
    let has = |action: &str, target: &str| {
        events
            .iter()
            .any(|e| e.action == action && e.target == target)
    };
    assert!(has("session.bind", &sa.0), "{events:?}");
    assert!(has("approval.ask", "ap-1"));
    assert!(has("task.stop", &ta.0));
    assert!(
        !events
            .iter()
            .any(|e| e.target == tb_id.0 || e.actor.ends_with(&*tb_id.0))
    );
    assert!(
        events.windows(2).all(|w| w[0].seq < w[1].seq),
        "oldest first"
    );
}

#[tokio::test]
async fn control_from_attach_is_recorded_like_the_website() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "src").await;
    a.send(&WorkerMsg::AttachControl {
        session: s.clone(),
        taken: true,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        tb.snapshot()
            .await
            .sessions
            .iter()
            .any(|x| x.id == s && x.controlled)
    );
    a.send(&WorkerMsg::AttachControl {
        session: s.clone(),
        taken: false,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!tb.snapshot().await.sessions.iter().any(|x| x.controlled));
    let audit = tb.audit().await;
    let take = audit
        .iter()
        .find(|e| e.action == "session.control.take")
        .unwrap();
    assert_eq!(
        (take.target.as_str(), take.detail.as_deref()),
        (s.0.as_str(), Some("from=attach"))
    );
    assert_eq!(tb.audited("session.control.release", &s.0).await, 1);
}
