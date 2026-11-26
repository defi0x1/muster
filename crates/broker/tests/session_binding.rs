//! T-06: session binding. A frame acts only on sessions bound to the connection it came on.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use futures_util::SinkExt;

use muster_proto::api::{SessionState, Step, StepKind};
use muster_proto::worker::{BrokerMsg, Outcome, WorkerMsg};
use muster_proto::{ApprovalId, SessionId};

fn step() -> Step {
    Step {
        kind: StepKind::Notice,
        text: "hi".into(),
        tool: None,
        at_ms: 1,
    }
}

async fn steps(tb: &common::TestBroker, s: &SessionId) -> Vec<Step> {
    let (code, body) = tb
        .person("GET", &format!("/api/sessions/{s}/steps"), "")
        .await;
    assert_eq!(code, 200);
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn frame_for_a_session_the_broker_did_not_start_is_dropped_and_audited() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let ghost = SessionId("s-ghost".into());
    a.send(&WorkerMsg::Event {
        session: ghost.clone(),
        event: step(),
    })
    .await;
    a.send(&WorkerMsg::Say {
        session: ghost.clone(),
        to: "communicator".into(),
        text: "hi".into(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(tb.audited("frame.dropped", "s-ghost").await, 2);
    let (code, _) = tb.person("GET", "/api/sessions/s-ghost/steps", "").await;
    assert_eq!(code, 404);
    assert!(tb.snapshot().await.messages.is_empty());
}

#[tokio::test]
async fn a_forged_field_naming_another_worker_is_ignored() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let mut b = tb.pair("beta").await;
    let sa = tb.start_session(&mut a, "a").await;
    let sb = tb.start_session(&mut b, "b").await;

    // A says it is B: the broker still names A as the sender.
    a.send_raw(&format!(
        r#"{{"type":"say","session":"{sa}","to":"beta","text":"hello","worker":"{}","from":"beta"}}"#,
        b.id
    ))
    .await;
    match b.next().await {
        BrokerMsg::Deliver {
            session,
            from,
            text,
        } => {
            assert_eq!(session, sb);
            assert!(from.starts_with("alpha/"), "{from}");
            assert_eq!(text, "hello");
        }
        other => panic!("expected Deliver, got {other:?}"),
    }

    // A frame for B's session with a forged worker field is dropped.
    a.send_raw(&format!(
        r#"{{"type":"event","session":"{sb}","worker":"{}","event":{{"kind":"notice","text":"x","tool":null,"at_ms":1}}}}"#,
        b.id
    ))
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(steps(&tb, &sb).await.is_empty());
    assert_eq!(tb.audited("frame.dropped", &sb.0).await, 1);
}

#[tokio::test]
async fn worker_a_cannot_act_on_worker_b_session() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let mut b = tb.pair("beta").await;
    let _sa = tb.start_session(&mut a, "a").await;
    let sb = tb.start_session(&mut b, "b").await;

    for m in [
        WorkerMsg::Event {
            session: sb.clone(),
            event: step(),
        },
        WorkerMsg::Screen {
            session: sb.clone(),
            data: "aGk=".into(),
        },
        WorkerMsg::PermissionAsk {
            session: sb.clone(),
            approval: ApprovalId("ap-1".into()),
            tool: "Bash".into(),
            summary: "rm".into(),
        },
        WorkerMsg::Pushed {
            session: sb.clone(),
            head: "x".into(),
            summary: "x".into(),
        },
        WorkerMsg::SessionStarted {
            session: sb.clone(),
        },
        WorkerMsg::SessionEnded {
            session: sb.clone(),
            outcome: Outcome::Failed,
        },
    ] {
        a.send(&m).await;
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(tb.audited("frame.dropped", &sb.0).await, 6);
    let snap = tb.snapshot().await;
    let s = snap.sessions.iter().find(|s| s.id == sb).unwrap();
    assert_eq!(s.state, SessionState::Working);
    assert!(snap.approvals.is_empty());
    assert!(snap.tasks.iter().all(|t| t.pull_request.is_none()));
    assert!(steps(&tb, &sb).await.is_empty());
    // B's own frames still work.
    b.send(&WorkerMsg::Event {
        session: sb.clone(),
        event: step(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(steps(&tb, &sb).await.len(), 1);
}

#[tokio::test]
async fn after_reconnect_old_sessions_need_a_rebind() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let sa = tb.start_session(&mut a, "a").await;
    let mut a = tb.reconnect(a).await;

    a.send(&WorkerMsg::Event {
        session: sa.clone(),
        event: step(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(steps(&tb, &sa).await.is_empty());
    assert_eq!(tb.audited("frame.dropped", &sa.0).await, 1);

    // Re-bind, then the same frame is accepted.
    a.send(&WorkerMsg::SessionStarted {
        session: sa.clone(),
    })
    .await;
    a.send(&WorkerMsg::Event {
        session: sa.clone(),
        event: step(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(steps(&tb, &sa).await.len(), 1);

    // After the session ends its id is dead, and it cannot be re-bound.
    a.send(&WorkerMsg::SessionEnded {
        session: sa.clone(),
        outcome: Outcome::Done,
    })
    .await;
    a.send(&WorkerMsg::SessionStarted {
        session: sa.clone(),
    })
    .await;
    a.send(&WorkerMsg::Event {
        session: sa.clone(),
        event: step(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(steps(&tb, &sa).await.len(), 1);
    assert_eq!(tb.audited("frame.dropped", &sa.0).await, 3);
}

#[tokio::test]
async fn a_frame_over_max_frame_closes_the_connection() {
    let tb = common::start().await;
    let mut a = tb.pair("alpha").await;
    let big = "x".repeat(muster_proto::MAX_FRAME + 1);
    let _ =
        a.ws.send(tokio_tungstenite::tungstenite::Message::Text(big.into()))
            .await;
    assert!(a.try_next(Duration::from_secs(2)).await.is_none());
    tokio::time::sleep(Duration::from_millis(200)).await;
    let snap = tb.snapshot().await;
    assert_eq!(
        snap.workers[0].state,
        muster_proto::api::WorkerState::Offline
    );
}
