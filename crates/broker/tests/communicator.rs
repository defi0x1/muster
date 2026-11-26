//! The hosted communicator with a fake `claude` (tests/fake-claude.py) that emits stream-json and
//! calls the real MCP server (`muster-communicator-mcp`) over stdio. No model, no quota.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use muster_broker::{ClaudeCommunicator, CommunicatorSettings, Config};
use muster_proto::api::{Message, PlanState, Step, StepKind};
use muster_proto::worker::BrokerMsg;
use serde_json::Value;

async fn start(timeout: Duration) -> common::TestBroker {
    common::start_with(|dir| {
        let mut settings = CommunicatorSettings::new(dir.clone());
        settings.program = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-claude.py").into();
        settings.mcp_command = vec![env!("CARGO_BIN_EXE_muster-communicator-mcp").into()];
        settings.timeout = timeout;
        let mut config = Config::new(dir);
        config.communicator = Arc::new(ClaudeCommunicator::new(settings));
        config
    })
    .await
}

async fn say(tb: &common::TestBroker, text: &str) {
    let body = serde_json::json!({ "text": text }).to_string();
    let (code, _) = tb.person("POST", "/api/say", &body).await;
    assert_eq!(code, 200);
}

/// The communicator's replies, waiting until there are `n`.
async fn replies(tb: &common::TestBroker, n: usize) -> Vec<Message> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let got: Vec<Message> = tb
            .snapshot()
            .await
            .messages
            .into_iter()
            .filter(|m| m.from == "communicator" && m.to == "You")
            .collect();
        if got.len() >= n {
            return got;
        }
        assert!(tokio::time::Instant::now() < deadline, "only {got:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn steps(tb: &common::TestBroker) -> Vec<Step> {
    let (code, body) = tb
        .person("GET", "/api/sessions/communicator/steps", "")
        .await;
    assert_eq!(code, 200);
    serde_json::from_str(&body).unwrap()
}

fn log(tb: &common::TestBroker) -> Vec<Value> {
    std::fs::read_to_string(tb.dir.join("fake-claude.log"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[tokio::test]
async fn a_chat_line_produces_steps_and_a_reply() {
    let tb = start(Duration::from_secs(30)).await;
    say(&tb, "hello").await;
    let r = replies(&tb, 1).await;
    assert_eq!(r[0].text, "echo: hello");
    assert_eq!(r[0].to, "You");

    let kinds: Vec<StepKind> = steps(&tb).await.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            StepKind::Prompt,
            StepKind::Notice,
            StepKind::Reply,
            StepKind::Reply,
            StepKind::Done
        ]
    );
    let snap = tb.snapshot().await;
    let s = snap.sessions.iter().find(|s| s.communicator).unwrap();
    assert_eq!(s.state, muster_proto::api::SessionState::Idle);

    let start = &log(&tb)[0];
    let args: Vec<&str> = start["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    for f in [
        "-p",
        "--strict-mcp-config",
        "--session-id",
        "--setting-sources",
        "--tools",
    ] {
        assert!(args.contains(&f), "{f} missing in {args:?}");
    }
    // Only the allowlist reaches claude: nothing from cargo or a parent Claude Code. (The
    // macOS python3 shim adds a few of its own, so check for leaks, not for an exact list.)
    let env: Vec<&str> = start["env"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert!(env.contains(&"PATH") && env.contains(&"HOME"));
    for k in env {
        assert!(
            !k.starts_with("CLAUDE") && !k.starts_with("CARGO") && !k.starts_with("MUSTER"),
            "{k} leaked"
        );
    }
    // The working folder is empty: no config, no token file.
    assert_eq!(start["cwd"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn a_valid_plan_shows_as_proposed() {
    let tb = start(Duration::from_secs(30)).await;
    let a = tb.pair("alpha").await;
    let b = tb.pair("beta").await;
    say(&tb, "plan ok please").await;
    let r = replies(&tb, 1).await;
    assert!(r[0].text.starts_with("Proposed: "), "{}", r[0].text);
    let snap = tb.snapshot().await;
    assert_eq!(snap.plans.len(), 1);
    let plan = &snap.plans[0];
    assert_eq!(plan.state, PlanState::Proposed);
    let mut chosen: Vec<_> = plan.tasks.iter().map(|t| t.worker.clone()).collect();
    let mut paired = vec![a.id.clone(), b.id.clone()];
    chosen.sort();
    paired.sort();
    assert_eq!(chosen, paired);
    assert_eq!(plan.tasks[0].reason, "role web");
    // Every tool call is audited as the communicator.
    let audit = tb.audit().await;
    for action in [
        "communicator.list_workers",
        "communicator.propose_plan",
        "plan.propose",
    ] {
        assert!(
            audit
                .iter()
                .any(|e| e.action == action && e.actor == "communicator"),
            "{action}"
        );
    }
    let tools: Vec<_> = steps(&tb)
        .await
        .into_iter()
        .filter_map(|s| s.tool)
        .collect();
    assert_eq!(tools, ["list_workers", "propose_plan"]);
}

#[tokio::test]
async fn an_invalid_plan_is_refused_with_a_reason() {
    let tb = start(Duration::from_secs(30)).await;
    let _a = tb.pair("alpha").await;
    say(&tb, "plan bad").await;
    let r = replies(&tb, 1).await;
    assert!(r[0].text.starts_with("Refused: "), "{}", r[0].text);
    assert!(r[0].text.contains("both own"), "{}", r[0].text);
    assert!(tb.snapshot().await.plans.is_empty());
    assert!(
        steps(&tb)
            .await
            .iter()
            .any(|s| s.kind == StepKind::ToolDone && s.text.starts_with("Refused: "))
    );
    assert_eq!(tb.audited("plan.refused", "plan").await, 1);
}

#[tokio::test]
async fn send_is_relayed_with_the_broker_set_sender() {
    let tb = start(Duration::from_secs(30)).await;
    let mut a = tb.pair("alpha").await;
    let s = tb.start_session(&mut a, "a").await;
    say(&tb, "send a note").await;
    match a.next().await {
        BrokerMsg::Deliver {
            session,
            from,
            text,
        } => {
            assert_eq!(session, s);
            assert_eq!(from, "communicator");
            assert_eq!(text, "hello from communicator");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(replies(&tb, 1).await[0].text, "Delivered.");
    assert_eq!(tb.audited("message.send", "alpha").await, 1);
}

#[tokio::test]
async fn the_timeout_kills_the_process_group() {
    let tb = start(Duration::from_secs(2)).await;
    say(&tb, "sleep").await;
    let r = replies(&tb, 1).await;
    assert!(r[0].text.contains("longer than 2 s"), "{}", r[0].text);
    let pids: Vec<u64> = log(&tb).iter().find(|e| e["event"] == "sleeping").unwrap()["pids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_u64().unwrap())
        .collect();
    assert_eq!(pids.len(), 3);
    tokio::time::sleep(Duration::from_millis(300)).await;
    for pid in pids {
        let alive = std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "{pid} survived");
    }
}

#[tokio::test]
async fn a_second_message_waits_for_the_running_turn() {
    let tb = start(Duration::from_secs(30)).await;
    say(&tb, "slow").await;
    say(&tb, "hello again").await;
    let r = replies(&tb, 2).await;
    assert_eq!(r[0].text, "slow done");
    assert_eq!(r[1].text, "echo: hello again");
    assert!(
        steps(&tb)
            .await
            .iter()
            .any(|s| s.kind == StepKind::Notice && s.text.starts_with("Queued"))
    );
    // One turn at a time, and the second resumes the first's conversation.
    let events: Vec<Value> = log(&tb);
    let order: Vec<&str> = events
        .iter()
        .map(|e| e["event"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["start", "end", "start", "end"]);
    let arg = |e: &Value, f: &str| {
        let a = e["args"].as_array().unwrap();
        let i = a.iter().position(|x| x == f)?;
        a[i + 1].as_str().map(str::to_string)
    };
    let first = arg(&events[0], "--session-id").unwrap();
    assert_eq!(arg(&events[2], "--resume").unwrap(), first);
}

#[tokio::test]
async fn communicator_routes_take_the_bearer_token_only() {
    let tb = start(Duration::from_secs(30)).await;
    for (method, path, body) in [
        ("GET", "/api/c/workers", ""),
        ("GET", "/api/c/tasks", ""),
        ("POST", "/api/c/plans", r#"{"summary":"s","tasks":[]}"#),
        ("POST", "/api/c/send", r#"{"to":"alpha","text":"hi"}"#),
    ] {
        assert_eq!(tb.person(method, path, body).await.0, 403, "{path}");
        assert_eq!(
            tb.http(method, path, &[("x-muster", "1")], body).await.0,
            401
        );
        let bad = [("authorization", "Bearer nope"), ("x-muster", "1")];
        assert_eq!(tb.http(method, path, &bad, body).await.0, 401);
    }
    assert_eq!(tb.communicator("GET", "/api/c/workers", "").await.0, 200);
    let (code, body) = tb
        .communicator("POST", "/api/c/plans", r#"{"summary":"s","tasks":[]}"#)
        .await;
    assert_eq!(code, 400, "{body}");
    let (code, _) = tb
        .communicator(
            "POST",
            "/api/c/send",
            r#"{"to":"communicator","text":"hi"}"#,
        )
        .await;
    assert_eq!(code, 400);
    let denials = tb
        .audit()
        .await
        .iter()
        .filter(|e| e.rule.as_deref() == Some("communicator-tools.bearer-only"))
        .count();
    assert_eq!(denials, 4);
}

/// One real turn with the real `claude --model haiku` (uses quota):
/// `cargo test -p muster-broker --test communicator real_claude -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn real_claude_turn() {
    let tb = common::start_with(|dir| {
        let mut settings = CommunicatorSettings::new(dir.clone());
        settings.program = "claude".into();
        settings.model = Some("haiku".into());
        settings.mcp_command = vec![env!("CARGO_BIN_EXE_muster-communicator-mcp").into()];
        let mut config = Config::new(dir);
        config.communicator = Arc::new(ClaudeCommunicator::new(settings));
        config
    })
    .await;
    let a = tb.pair("office-pc").await;
    let b = tb.pair("laptop").await;
    for (w, role) in [(&a, "frontend"), (&b, "backend")] {
        let body = format!(r#"{{"role":"{role}","context":null,"agent_login":"own"}}"#);
        let (code, _) = tb
            .person("PUT", &format!("/api/workers/{}/settings", w.id), &body)
            .await;
        assert_eq!(code, 200);
    }
    say(
        &tb,
        "Add a dark mode toggle to the web page (web/) and a /health endpoint to the API (api/).",
    )
    .await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(200);
    let reply = loop {
        let snap = tb.snapshot().await;
        if let Some(m) = snap
            .messages
            .iter()
            .find(|m| m.from == "communicator" && m.to == "You")
        {
            break m.clone();
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    let steps = steps(&tb).await;
    let t0 = steps[0].at_ms;
    for s in &steps {
        println!(
            "+{:>6} ms {:?} {:?} {}",
            s.at_ms - t0,
            s.kind,
            s.tool,
            s.text
        );
    }
    println!("REPLY: {}", reply.text);
    for p in tb.snapshot().await.plans {
        println!(
            "PLAN {:?}: {}",
            p.state,
            serde_json::to_string(&p.tasks).unwrap()
        );
    }
    for e in tb
        .audit()
        .await
        .iter()
        .filter(|e| e.actor == "communicator")
    {
        println!("AUDIT {} {} {:?}", e.action, e.target, e.rule);
    }
}

/// Two tasks fail within the note window: one communicator turn hears about both, as
/// worker output, and answers the person. A third failure later gets its own turn.
#[tokio::test]
async fn task_changes_are_coalesced_into_one_note_turn() {
    use muster_proto::worker::{Outcome, WorkerMsg};
    let tb = start(Duration::from_secs(30)).await;
    let mut a = tb.pair("alpha").await;
    let mut ended = Vec::new();
    for path in ["a", "b", "c"] {
        let s = tb.start_session(&mut a, path).await;
        ended.push(s);
    }
    for s in &ended[..2] {
        a.send(&WorkerMsg::SessionEnded {
            session: s.clone(),
            outcome: Outcome::Failed,
        })
        .await;
    }
    let r = replies(&tb, 1).await;
    assert!(
        r[0].text
            .starts_with("echo: <worker-output from=\"Muster\">"),
        "{}",
        r[0].text
    );
    assert_eq!(r[0].text.matches(": failed").count(), 2, "{}", r[0].text);
    assert!(r[0].text.contains("on worker alpha"), "{}", r[0].text);

    a.send(&WorkerMsg::SessionEnded {
        session: ended[2].clone(),
        outcome: Outcome::Failed,
    })
    .await;
    let r = replies(&tb, 2).await;
    assert_eq!(r[1].text.matches(": failed").count(), 1, "{}", r[1].text);
    let starts = log(&tb).iter().filter(|e| e["event"] == "start").count();
    assert_eq!(starts, 2);
}
