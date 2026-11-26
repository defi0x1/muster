//! A lent login reaches the agent's environment exactly as SP-1 proved it (ADR-026).
//! Fake broker, fake agent; no real Claude.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use common::*;
use muster_proto::worker::{BrokerMsg, Lease, Secret, WorkerMsg};

type Env = serde_json::Map<String, serde_json::Value>;

async fn env_for(id: &str, lease: Option<Lease>, lease_env: Option<Secret>) -> (Env, Fixture) {
    let fx = Fixture::new();
    let mut b = FakeBroker::start(0, false).await;
    let _w = Worker::spawn(&fx.folder, &b.url(), &[], &fake_agent_cmd());
    b.wait_for("proof", |m| matches!(m, WorkerMsg::Proof { .. }))
        .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let log = fx.log(id);
    let BrokerMsg::StartSession(mut s) =
        fx.start(id, &format!("t-{id}"), &format!("log={}", log.display()))
    else {
        unreachable!()
    };
    s.lease = lease;
    s.lease_env = lease_env;
    b.send(BrokerMsg::StartSession(s));
    let raw = wait_file(&log.join("env.json")).await;
    (serde_json::from_str(&raw).unwrap(), fx)
}

#[tokio::test]
async fn proxy_lease_sets_base_url_bearer_and_an_empty_config_dir() {
    let (env, _fx) = env_for(
        "s-lp",
        Some(Lease {
            base_url: "http://127.0.0.1:7777/lease/anthropic".into(),
            bearer: Secret("muster-lease-test".into()),
        }),
        None,
    )
    .await;
    assert_eq!(
        env["ANTHROPIC_BASE_URL"],
        "http://127.0.0.1:7777/lease/anthropic"
    );
    assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "muster-lease-test");
    assert_eq!(env["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"], "1");
    let cfg = std::path::PathBuf::from(env["CLAUDE_CONFIG_DIR"].as_str().unwrap());
    assert!(cfg.ends_with(".muster/sessions/s-lp/claude"), "{cfg:?}");
    for k in ["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"] {
        assert!(!env.contains_key(k), "{k}");
    }
}

#[tokio::test]
async fn env_lease_sets_the_oauth_token_only() {
    let (env, _fx) = env_for("s-le", None, Some(Secret("sk-ant-oat01-test".into()))).await;
    assert_eq!(env["CLAUDE_CODE_OAUTH_TOKEN"], "sk-ant-oat01-test");
    assert_eq!(env["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"], "1");
    assert!(env.contains_key("CLAUDE_CONFIG_DIR"));
    assert!(!env.contains_key("ANTHROPIC_BASE_URL"));
    assert!(env.keys().all(|k| !k.contains("REFRESH")), "{env:?}");
}

#[tokio::test]
async fn no_lease_keeps_the_own_login() {
    let (env, _fx) = env_for("s-lo", None, None).await;
    for k in [
        "ANTHROPIC_BASE_URL",
        "ANTHROPIC_AUTH_TOKEN",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CONFIG_DIR",
    ] {
        assert!(!env.contains_key(k), "{k}");
    }
}
