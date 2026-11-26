//! Wire types, IDs and errors shared by the broker, the worker and the web UI. No I/O.
//!
//! Two protocols live here:
//! - [`worker`]: frames on the WebSocket between a worker and the broker (JSON, one frame per message).
//! - [`api`]: what the web UI reads over REST and SSE. Its TypeScript types are generated with ts-rs
//!   into `web/src/gen` by `cargo test -p muster-proto`.
//!
//! Times are milliseconds since the Unix epoch, passed in by the caller (this crate has no clock).

pub mod api;
pub mod worker;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Largest WebSocket frame either side sends or accepts (spec, Performance: cap frames near 16 KB).
pub const MAX_FRAME: usize = 16 * 1024;

/// Log filter directives every Muster process adds last, so even `RUST_LOG=trace` never prints
/// wire payloads: tungstenite logs whole frames at trace (StartSession carries lease bearers and
/// Git proxy secrets), and the HTTP crates see the lease proxy's headers.
pub const LOG_QUIET: &[&str] = &[
    "tungstenite=debug",
    "tokio_tungstenite=debug",
    "hyper=debug",
    "hyper_util=debug",
    "h2=debug",
    "reqwest=debug",
];

/// Largest pty chunk put in one [`worker::WorkerMsg::Screen`] frame, leaving room for base64 and JSON.
pub const MAX_SCREEN_CHUNK: usize = 8 * 1024;

macro_rules! id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
        #[ts(export)]
        pub struct $name(pub String);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id!(
    /// A worker, for example `w-3f9a`.
    WorkerId
);
id!(
    /// A task, for example `t-101`. Also the branch name `muster/<task>`.
    TaskId
);
id!(
    /// One agent run on a worker.
    SessionId
);
id!(
    /// An approval the person decides.
    ApprovalId
);
id!(
    /// A plan the communicator proposed.
    PlanId
);
id!(
    /// A chat or peer message.
    MessageId
);

impl TaskId {
    /// The only branch this task may push to (ADR-008).
    pub fn branch(&self) -> String {
        format!("muster/{}", self.0)
    }
}

/// Where a worker runs (ADR-014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WorkerScope {
    /// One folder, run from a terminal tab.
    Folder,
    /// The whole computer, run as a service.
    Computer,
}

/// Where a worker's agents get their login (ADR-015, ADR-026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AgentLogin {
    /// Lent by the broker through its credential proxy: the agent holds only a per-session bearer.
    #[default]
    BrokerProxy,
    /// Lent by the broker as an access token in the agent's environment (fallback).
    BrokerEnv,
    /// The agent login already on the worker. No lease.
    Own,
}

/// The agent a session runs. Claude only in the first build; Codex once it is installed and tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Agent {
    #[default]
    Claude,
    Codex,
}
