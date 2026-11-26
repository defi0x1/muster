//! Pairing (F-1, R-01): unknown keys get a code and no trust until the person confirms it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signer, SigningKey};
use muster_proto::worker::{BrokerMsg, WorkerMsg};

#[tokio::test]
async fn unknown_key_gets_a_code_and_no_trust_until_confirm() {
    let tb = common::start().await;
    let mut w =
        common::FakeWorker::connect(tb.port, SigningKey::from_bytes(&rand::random()), "alpha")
            .await;
    let code = match w.handshake().await {
        BrokerMsg::PairPending { code } => code,
        other => panic!("expected PairPending, got {other:?}"),
    };
    assert_eq!(code.len(), 7);
    assert!(code.chars().enumerate().all(|(i, c)| if i == 3 {
        c == '-'
    } else {
        c.is_ascii_digit()
    }));

    // Listed as a pairing, not a worker; nothing comes before the person confirms.
    let snap = tb.snapshot().await;
    assert!(snap.workers.is_empty());
    assert_eq!(snap.pairings.len(), 1);
    assert_eq!(snap.pairings[0].code, code);
    assert!(w.try_next(Duration::from_millis(200)).await.is_none());

    let (s, body) = tb
        .person(
            "POST",
            &format!("/api/pairings/{}/confirm", snap.pairings[0].id),
            "",
        )
        .await;
    assert_eq!(s, 200);
    let worker: muster_proto::api::Worker = serde_json::from_str(&body).unwrap();
    match w.next().await {
        BrokerMsg::Welcome { worker: id, name } => {
            assert_eq!(id, worker.id);
            assert_eq!(name, "alpha");
        }
        other => panic!("expected Welcome, got {other:?}"),
    }
    let snap = tb.snapshot().await;
    assert_eq!(snap.workers.len(), 1);
    assert!(snap.pairings.is_empty());

    // The known key reconnects without pairing again.
    w.id = worker.id;
    let w = tb.reconnect(w).await;
    assert_eq!(tb.snapshot().await.workers.len(), 1);
    drop(w);
}

#[tokio::test]
async fn wrong_signature_is_rejected() {
    let tb = common::start().await;
    let mut w =
        common::FakeWorker::connect(tb.port, SigningKey::from_bytes(&rand::random()), "alpha")
            .await;
    w.send(&w.hello()).await;
    assert!(matches!(w.next().await, BrokerMsg::Challenge { .. }));
    // Signed the wrong bytes.
    let signature = B64.encode(w.key.sign(b"not the nonce").to_bytes());
    w.send(&WorkerMsg::Proof { signature }).await;
    assert!(matches!(w.next().await, BrokerMsg::Rejected { .. }));
    let snap = tb.snapshot().await;
    assert!(snap.workers.is_empty() && snap.pairings.is_empty());
    assert_eq!(
        tb.audit()
            .await
            .iter()
            .filter(|e| e.action == "pair.rejected")
            .count(),
        1
    );
}

#[tokio::test]
async fn a_signature_from_another_key_is_rejected() {
    let tb = common::start().await;
    let mut w =
        common::FakeWorker::connect(tb.port, SigningKey::from_bytes(&rand::random()), "alpha")
            .await;
    w.send(&w.hello()).await;
    let nonce = match w.next().await {
        BrokerMsg::Challenge { nonce } => B64.decode(nonce).unwrap(),
        other => panic!("{other:?}"),
    };
    let other = SigningKey::from_bytes(&rand::random());
    let signature = B64.encode(other.sign(&nonce).to_bytes());
    w.send(&WorkerMsg::Proof { signature }).await;
    assert!(matches!(w.next().await, BrokerMsg::Rejected { .. }));
    assert!(tb.snapshot().await.workers.is_empty());
}

#[tokio::test]
async fn rejected_pairing_trusts_nothing() {
    let tb = common::start().await;
    let mut w =
        common::FakeWorker::connect(tb.port, SigningKey::from_bytes(&rand::random()), "alpha")
            .await;
    assert!(matches!(w.handshake().await, BrokerMsg::PairPending { .. }));
    let id = tb.snapshot().await.pairings[0].id.clone();
    let (s, _) = tb
        .person("POST", &format!("/api/pairings/{id}/reject"), "")
        .await;
    assert_eq!(s, 200);
    assert!(matches!(w.next().await, BrokerMsg::Rejected { .. }));
    let snap = tb.snapshot().await;
    assert!(snap.workers.is_empty() && snap.pairings.is_empty());
}

#[tokio::test]
async fn a_pairing_is_removed_when_its_worker_disconnects() {
    let tb = common::start().await;
    let mut w =
        common::FakeWorker::connect(tb.port, SigningKey::from_bytes(&rand::random()), "alpha")
            .await;
    assert!(matches!(w.handshake().await, BrokerMsg::PairPending { .. }));
    assert_eq!(tb.snapshot().await.pairings.len(), 1);
    drop(w);
    let deadline = tokio::time::Instant::now() + common::WAIT;
    while !tb.snapshot().await.pairings.is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "pairing still listed"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn a_ping_while_pairing_keeps_the_pairing() {
    use futures_util::SinkExt;
    let tb = common::start().await;
    let mut w =
        common::FakeWorker::connect(tb.port, SigningKey::from_bytes(&rand::random()), "alpha")
            .await;
    assert!(matches!(w.handshake().await, BrokerMsg::PairPending { .. }));
    w.ws.send(tokio_tungstenite::tungstenite::Message::Ping(
        Vec::new().into(),
    ))
    .await
    .unwrap();
    assert!(w.try_next(Duration::from_millis(200)).await.is_none());
    let snap = tb.snapshot().await;
    assert_eq!(snap.pairings.len(), 1);
    let (s, _) = tb
        .person(
            "POST",
            &format!("/api/pairings/{}/confirm", snap.pairings[0].id),
            "",
        )
        .await;
    assert_eq!(s, 200);
    assert!(matches!(w.next().await, BrokerMsg::Welcome { .. }));
}
