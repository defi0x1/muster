//! Frames between a worker and the broker, one JSON object per WebSocket text frame.
//!
//! Connection order: the worker sends [`WorkerMsg::Hello`]; the broker answers
//! [`BrokerMsg::Challenge`]; the worker signs the nonce with its ed25519 key and sends
//! [`WorkerMsg::Proof`]. A known key gets [`BrokerMsg::Welcome`]. An unknown key gets
//! [`BrokerMsg::PairPending`] with a code; the person confirms it on the website, then Welcome.
//!
//! Identity: the broker binds the worker id to the connection. Nothing a worker sends names its
//! own worker, and every `session` field is checked against the sessions the broker started on
//! that connection (security review T-06).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AgentLogin, ApprovalId, SessionId, TaskId, WorkerScope};

/// Worker to broker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkerMsg {
    Hello {
        /// ed25519 public key, base64 (standard, padded).
        public_key: String,
        /// Shown on the website; defaults to the folder name.
        name: String,
        folder: String,
        scope: WorkerScope,
        agent_login: AgentLogin,
        version: String,
    },
    /// ed25519 signature over the challenge nonce bytes, base64.
    Proof { signature: String },
    /// A session started by [`BrokerMsg::StartSession`] is running.
    SessionStarted { session: SessionId },
    /// A structured event from the agent (hooks or transcript, never parsed from the screen).
    Event {
        session: SessionId,
        event: crate::api::Step,
    },
    /// Raw pty output, base64, at most [`crate::MAX_SCREEN_CHUNK`] bytes before encoding.
    Screen { session: SessionId, data: String },
    /// The agent wants something the policy does not allow; the session waits.
    PermissionAsk {
        session: SessionId,
        approval: ApprovalId,
        tool: String,
        summary: String,
    },
    /// The person answered a permission prompt in the tab, so the website can close it.
    PermissionAnsweredInTab {
        session: SessionId,
        approval: ApprovalId,
        allowed: bool,
    },
    /// The person typed into an agent in a tab and it began changing files (F-8).
    OwnSession {
        session: SessionId,
        title: String,
        paths: Vec<String>,
    },
    /// More paths an own session changes.
    OwnedPaths {
        session: SessionId,
        paths: Vec<String>,
    },
    /// A session sends a message to a worker, a session or the communicator (peer tools).
    Say {
        session: SessionId,
        to: String,
        text: String,
    },
    /// A session asks which other workers there are (peer tool `list_workers`). The broker
    /// answers with [`BrokerMsg::Workers`] carrying the same `id`.
    ListWorkers { session: SessionId, id: u64 },
    /// The branch was pushed through the Git proxy; the broker opens the pull request.
    Pushed {
        session: SessionId,
        head: String,
        summary: String,
    },
    SessionEnded {
        session: SessionId,
        outcome: Outcome,
    },
    /// `muster attach` on the worker's computer took (or gave back) control of the session:
    /// typing from there reaches the agent. Recorded like Take control on the website (F-9).
    AttachControl { session: SessionId, taken: bool },
}

/// Broker to worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BrokerMsg {
    /// Random nonce to sign, base64.
    Challenge {
        nonce: String,
    },
    /// Unknown key: show this code in the tab; the person confirms it on the website.
    PairPending {
        code: String,
    },
    Welcome {
        worker: crate::WorkerId,
        name: String,
    },
    Rejected {
        reason: String,
    },
    StartSession(StartSession),
    /// Bytes typed from the website after Take control, base64.
    Input {
        session: SessionId,
        data: String,
    },
    /// A message for a running session: a note from the person, the communicator or a peer.
    Deliver {
        session: SessionId,
        from: String,
        text: String,
    },
    Decide {
        session: SessionId,
        approval: ApprovalId,
        allow: bool,
    },
    /// Send the current screen so a newly opened view can draw it.
    Snapshot {
        session: SessionId,
    },
    Resize {
        session: SessionId,
        cols: u16,
        rows: u16,
    },
    Stop {
        session: SessionId,
    },
    /// The person paused the task: SIGSTOP the agent's process group.
    Pause {
        session: SessionId,
    },
    /// SIGCONT the agent's process group.
    Resume {
        session: SessionId,
    },
    /// The answer to [`WorkerMsg::ListWorkers`]: text for the agent, or why it was refused.
    Workers {
        session: SessionId,
        id: u64,
        ok: bool,
        text: String,
    },
    /// An own session got its task and branch.
    OwnSessionTask {
        session: SessionId,
        task: TaskId,
    },
    /// The Git proxy URL (per-task secret) an own session pushes to, sent after
    /// [`BrokerMsg::OwnSessionTask`]. Until it arrives the worker only commits locally.
    OwnSessionGit {
        session: SessionId,
        git_url: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StartSession {
    pub session: SessionId,
    pub task: TaskId,
    /// Session above this one in the tree (the communicator, or another session).
    pub parent: Option<SessionId>,
    pub title: String,
    /// Worker context, then session context, then the task goal (R-15).
    pub prompt: String,
    /// Clone and push URL through the Git proxy. Carries a per-task secret, never a GitHub token.
    pub git_url: String,
    pub base: String,
    /// Paths the task owns and may change.
    pub owned_paths: Vec<String>,
    /// Broker proxy login (ADR-026): the agent talks to the broker's credential proxy with a
    /// per-session bearer. None: the agent uses the worker's own login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<Lease>,
    /// Broker env login (fallback, ADR-026): the token for `CLAUDE_CODE_OAUTH_TOKEN`. Never a
    /// refresh token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_env: Option<Secret>,
}

/// Where a session's agent sends model requests, and the bearer it presents there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    /// For `ANTHROPIC_BASE_URL`, for example `http://127.0.0.1:7777/lease/anthropic`.
    pub base_url: String,
    /// Random, bound to one session and task. Not a credential anywhere but the broker's proxy.
    pub bearer: Secret,
}

/// A secret on the wire. Serialized as a plain string; `Debug` never prints it, so a logged
/// frame cannot leak it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Outcome {
    Done,
    Failed,
    Stopped,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_tagged_json() {
        let m = WorkerMsg::Proof {
            signature: "c2ln".into(),
        };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(s, r#"{"type":"proof","signature":"c2ln"}"#);
        assert_eq!(serde_json::from_str::<WorkerMsg>(&s).unwrap(), m);
    }

    #[test]
    fn lease_fields_are_optional_and_secrets_never_debug_print() {
        let old = r#"{"type":"start_session","session":"s-1","task":"t-1","parent":null,"title":"x","prompt":"p","git_url":"u","base":"main","owned_paths":[]}"#;
        let BrokerMsg::StartSession(s) = serde_json::from_str::<BrokerMsg>(old).unwrap() else {
            panic!("not a start");
        };
        assert_eq!((s.lease, s.lease_env), (None, None));
        let s = StartSession {
            lease: Some(Lease {
                base_url: "http://127.0.0.1:1/lease/anthropic".into(),
                bearer: Secret("bearer-xyz".into()),
            }),
            lease_env: Some(Secret("tok-xyz".into())),
            ..s
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            json.contains(r#""bearer":"bearer-xyz""#) && json.contains(r#""lease_env":"tok-xyz""#)
        );
        let dbg = format!("{s:?}");
        assert!(
            !dbg.contains("bearer-xyz") && !dbg.contains("tok-xyz"),
            "{dbg}"
        );
    }

    #[test]
    fn unknown_fields_cannot_name_the_sender() {
        // A forged `worker` field is ignored: identity comes from the connection.
        let s = r#"{"type":"say","session":"s-1","to":"w-2","text":"hi","worker":"w-9"}"#;
        let m: WorkerMsg = serde_json::from_str(s).unwrap();
        assert!(matches!(m, WorkerMsg::Say { .. }));
    }
}
