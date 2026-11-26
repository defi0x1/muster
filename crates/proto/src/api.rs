//! What the web UI reads and sends. TypeScript types are generated from these with ts-rs.
//!
//! Status words follow the spec's Vocabulary: Needs you, Failed, Working, Ready, Asleep, Offline.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Agent, AgentLogin, ApprovalId, MessageId, PlanId, SessionId, TaskId, WorkerId, WorkerScope,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WorkerState {
    Working,
    Ready,
    Asleep,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Worker {
    pub id: WorkerId,
    pub name: String,
    pub folder: String,
    pub scope: WorkerScope,
    pub state: WorkerState,
    pub agent_login: AgentLogin,
    /// Optional role, for example "reviewer" (ADR-023).
    pub role: Option<String>,
    pub context: Option<String>,
    /// Key fingerprint shown when pairing.
    pub fingerprint: String,
    #[ts(type = "number")]
    pub last_seen_ms: u64,
}

/// A worker that connected with an unknown key and waits for the person to confirm its code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Pairing {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub code: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TaskStatus {
    /// Waiting for a worker or for another task that owns the same files.
    Queued,
    Working,
    NeedsYou,
    /// Pull request open, ready to review.
    Ready,
    Merged,
    Failed,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TaskKind {
    /// Given by the communicator from an approved plan.
    Planned,
    /// The person typed straight into a worker's tab (F-8).
    OwnSession,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PullRequest {
    #[ts(type = "number")]
    pub number: u64,
    pub url: String,
    pub head: String,
    pub merged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub goal: String,
    pub kind: TaskKind,
    pub status: TaskStatus,
    pub worker: Option<WorkerId>,
    pub agent: Agent,
    pub branch: String,
    pub owned_paths: Vec<String>,
    pub pull_request: Option<PullRequest>,
    /// Why the communicator chose this worker (R-14).
    pub reason: Option<String>,
    pub plan: Option<PlanId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SessionState {
    Starting,
    Working,
    NeedsYou,
    Idle,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Session {
    pub id: SessionId,
    pub task: Option<TaskId>,
    pub worker: WorkerId,
    /// The session above this one in the tree; the communicator has none.
    pub parent: Option<SessionId>,
    pub communicator: bool,
    pub state: SessionState,
    /// Who is typing from the website after Take control, if anyone.
    pub controlled: bool,
    #[ts(type = "number")]
    pub started_ms: u64,
}

/// One structured step of a session (Steps view, F-9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Step {
    pub kind: StepKind,
    pub text: String,
    pub tool: Option<String>,
    #[ts(type = "number")]
    pub at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StepKind {
    Prompt,
    Tool,
    ToolDone,
    Permission,
    Notice,
    Reply,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ApprovalState {
    Open,
    Approved,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Approval {
    pub id: ApprovalId,
    pub session: SessionId,
    pub task: Option<TaskId>,
    pub worker: WorkerId,
    pub tool: String,
    pub summary: String,
    pub state: ApprovalState,
    /// "website" or "tab".
    pub decided_in: Option<String>,
}

/// A chat line or a message between sessions. `from` and `to` are display names set by the broker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Message {
    pub id: MessageId,
    pub from: String,
    pub to: String,
    pub text: String,
    /// Delivered or queued (target asleep or offline).
    pub queued: bool,
    #[ts(type = "number")]
    pub at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanTask {
    pub title: String,
    pub goal: String,
    pub worker: WorkerId,
    pub reason: String,
    pub owned_paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PlanState {
    Proposed,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Plan {
    pub id: PlanId,
    pub summary: String,
    pub tasks: Vec<PlanTask>,
    pub state: PlanState,
    #[ts(type = "number")]
    pub created_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AuditEvent {
    #[ts(type = "number")]
    pub seq: u64,
    #[ts(type = "number")]
    pub at_ms: u64,
    pub actor: String,
    pub action: String,
    pub target: String,
    /// "kept", "passes through" or "direct".
    pub route: String,
    /// The rule that decided, for policy checks.
    pub rule: Option<String>,
    /// A short fact such as `approvals=3`. Left out when empty, so older lines hash the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

/// Everything the Home screen needs in one read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Snapshot {
    pub repository: Option<String>,
    pub workers: Vec<Worker>,
    pub pairings: Vec<Pairing>,
    pub tasks: Vec<Task>,
    pub sessions: Vec<Session>,
    pub approvals: Vec<Approval>,
    pub plans: Vec<Plan>,
    pub messages: Vec<Message>,
}

/// One server-sent event. The UI applies it to its copy of [`Snapshot`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum Live {
    Worker(Worker),
    WorkerGone {
        id: WorkerId,
    },
    Pairing(Pairing),
    PairingGone {
        id: String,
    },
    Task(Task),
    Session(Session),
    Step {
        session: SessionId,
        step: Step,
    },
    Approval(Approval),
    Plan(Plan),
    Message(Message),
    Audit(AuditEvent),
    /// The vault's login changed, or it ends within a week (Needs you: Sign in again).
    Vault(VaultStatus),
}

/// What the person sends in the chat box. `@name` at the start addresses a worker or a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Say {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Decide {
    pub allow: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkerSettings {
    pub role: Option<String>,
    pub context: Option<String>,
    pub agent_login: AgentLogin,
}

/// Errors the API returns as JSON with a matching HTTP status.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ApiError {
    pub error: String,
}

/// Where pull requests live: GitHub, or the local fake forge (tests and trying Muster out).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ForgeKind {
    Github,
    Fake,
}

/// GET `/api/me`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Me {
    pub signed_in: bool,
    pub user: Option<String>,
    pub repository: Option<String>,
    pub forge: ForgeKind,
}

/// POST `/api/sessions/{id}/control`: take or give back control of a session's screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Control {
    pub take: bool,
}

/// GET `/api/vault`: the broker's lendable Claude login (ADR-026). Never the token itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VaultStatus {
    /// A token from `claude setup-token` is stored.
    pub present: bool,
    #[ts(type = "number | null")]
    pub expires_ms: Option<u64>,
    /// Whole days until it ends; 0 or less once it has ended.
    #[ts(type = "number | null")]
    pub days_left: Option<i64>,
    /// Needs you: it ends within 7 days, or has ended. Run `claude setup-token` and paste again.
    pub sign_in_again: bool,
}

/// PUT `/api/vault/claude`: store the token printed by `claude setup-token`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VaultPut {
    pub token: String,
    /// When the token ends. Default: 365 days from now.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub expires_ms: Option<u64>,
}
