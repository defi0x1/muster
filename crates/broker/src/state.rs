//! In-memory state behind one std mutex. Never held across an await: callers mutate, collect
//! what to send or save, drop the guard, then do the I/O.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use muster_proto::api::{
    Approval, Message, Pairing, Plan, Session, SessionState, Snapshot, Step, Task, TaskStatus,
    Worker, WorkerState,
};
use muster_proto::worker::BrokerMsg;
use muster_proto::{ApprovalId, MessageId, PlanId, SessionId, TaskId, WorkerId};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc, oneshot};

use crate::db::{self, Db};

/// Steps kept per session (F-9: memory only).
pub const STEPS_KEPT: usize = 500;
/// Chat lines kept in memory for the snapshot.
const MESSAGES_KEPT: usize = 200;

#[derive(Clone, Serialize, Deserialize)]
pub struct WorkerRec {
    pub worker: Worker,
    /// ed25519 public key, base64.
    pub public_key: String,
}

/// A live worker connection. Dropping `tx` ends the connection's writer.
pub struct Conn {
    pub id: u64,
    pub tx: mpsc::Sender<BrokerMsg>,
}

/// A worker that proved its key but is not trusted yet.
pub struct Pending {
    pub pairing: Pairing,
    pub rec: WorkerRec,
    /// Some(worker) on confirm, None on reject.
    pub reply: oneshot::Sender<Option<WorkerId>>,
}

pub struct Sess {
    pub info: Session,
    /// The connection this session is bound to (T-06). None after a disconnect until re-bound.
    pub conn: Option<u64>,
    pub steps: VecDeque<Step>,
    pub screen: broadcast::Sender<Vec<u8>>,
}

/// A message waiting for its target to come back (F-4.3).
#[derive(Clone, Serialize, Deserialize)]
pub struct Queued {
    pub message: MessageId,
    pub worker: WorkerId,
    /// None: for whichever session runs on the worker next.
    pub session: Option<SessionId>,
    pub from: String,
    pub text: String,
}

#[derive(Default)]
pub struct State {
    pub workers: BTreeMap<WorkerId, WorkerRec>,
    pub conns: HashMap<WorkerId, Conn>,
    pub pairings: BTreeMap<String, Pending>,
    pub tasks: BTreeMap<TaskId, Task>,
    /// Tasks the person paused (Pause): they stay paused when their worker reconnects, unlike a
    /// pause from sleep (R-07).
    pub paused_by_person: HashSet<TaskId>,
    /// Git proxy secret -> task (ADR-019).
    pub secrets: HashMap<String, TaskId>,
    pub task_secret: HashMap<TaskId, String>,
    pub sessions: BTreeMap<SessionId, Sess>,
    pub approvals: BTreeMap<ApprovalId, Approval>,
    pub plans: BTreeMap<PlanId, Plan>,
    pub messages: VecDeque<Message>,
    pub queue: Vec<Queued>,
    /// Browser cookie -> user.
    pub users: HashMap<String, String>,
    /// `state` values of sign-ins that were started and not finished yet.
    pub sign_in_states: Nonces,
    /// `state` values of GitHub App creations started from `/setup/github`.
    pub setup_states: Nonces,
    next_conn: u64,
}

/// One-time values a callback must bring back (OAuth `state`). Keeps the newest few.
#[derive(Default)]
pub struct Nonces(VecDeque<String>);

impl Nonces {
    const KEPT: usize = 32;

    pub fn add(&mut self, v: String) {
        self.0.push_back(v);
        if self.0.len() > Self::KEPT {
            self.0.pop_front();
        }
    }

    /// True once per value that was added.
    pub fn take(&mut self, v: &str) -> bool {
        match self.0.iter().position(|x| x == v) {
            Some(i) => {
                self.0.remove(i);
                true
            }
            None => false,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct SecretRec {
    pub secret: String,
    pub task: TaskId,
}

/// Who a message goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Worker(WorkerId),
    Session(SessionId),
    Communicator,
}

impl State {
    pub async fn load(db: &Db) -> Result<Self, sqlx::Error> {
        let mut s = State::default();
        for mut rec in db.all::<WorkerRec>(db::WORKER).await? {
            rec.worker.state = WorkerState::Offline;
            s.workers.insert(rec.worker.id.clone(), rec);
        }
        for mut t in db.all::<Task>(db::TASK).await? {
            // Nothing runs right after a restart: running work waits for its worker.
            if matches!(t.status, TaskStatus::Working | TaskStatus::NeedsYou) {
                t.status = TaskStatus::Paused;
            }
            s.tasks.insert(t.id.clone(), t);
        }
        for rec in db.all::<SecretRec>(db::SECRET).await? {
            // A secret of a task that ended is dead (ADR-019).
            if s.tasks
                .get(&rec.task)
                .is_none_or(|t| crate::git::ended(t.status))
            {
                db.delete(db::SECRET, &rec.secret).await?;
                continue;
            }
            s.task_secret.insert(rec.task.clone(), rec.secret.clone());
            s.secrets.insert(rec.secret, rec.task);
        }
        for p in db.all::<Plan>(db::PLAN).await? {
            s.plans.insert(p.id.clone(), p);
        }
        for a in db.all::<Approval>(db::APPROVAL).await? {
            s.approvals.insert(a.id.clone(), a);
        }
        for m in db.all::<Message>(db::MESSAGE).await? {
            s.add_message(m);
        }
        s.queue = db.all(db::QUEUED).await?;
        Ok(s)
    }

    /// Approvals asked so far for this task (audit).
    pub fn approvals_for(&self, t: &TaskId) -> usize {
        self.approvals
            .values()
            .filter(|a| a.task.as_ref() == Some(t))
            .count()
    }

    pub fn next_conn_id(&mut self) -> u64 {
        self.next_conn += 1;
        self.next_conn
    }

    pub fn add_message(&mut self, m: Message) {
        self.messages.push_back(m);
        if self.messages.len() > MESSAGES_KEPT {
            self.messages.pop_front();
        }
    }

    pub fn worker_by_key(&self, public_key: &str) -> Option<WorkerId> {
        self.workers
            .values()
            .find(|w| w.public_key == public_key)
            .map(|w| w.worker.id.clone())
    }

    /// Is this session bound to this exact connection of this worker (T-06)?
    pub fn bound(&self, session: &SessionId, worker: &WorkerId, conn: u64) -> bool {
        self.sessions.get(session).is_some_and(|s| {
            &s.info.worker == worker && s.conn == Some(conn) && s.info.state != SessionState::Ended
        })
    }

    /// The sender for a session's current connection, if it is bound to a live one.
    pub fn session_tx(&self, session: &SessionId) -> Option<mpsc::Sender<BrokerMsg>> {
        let s = self.sessions.get(session)?;
        let conn = self.conns.get(&s.info.worker)?;
        (s.conn == Some(conn.id) && s.info.state != SessionState::Ended).then(|| conn.tx.clone())
    }

    /// The newest running session of a worker on its live connection.
    pub fn live_session_of(&self, worker: &WorkerId) -> Option<SessionId> {
        self.sessions
            .values()
            .filter(|s| &s.info.worker == worker && !s.info.communicator)
            .filter(|s| self.session_tx(&s.info.id).is_some())
            .max_by_key(|s| s.info.started_ms)
            .map(|s| s.info.id.clone())
    }

    /// Resolve `@name` or a peer `to`: communicator, then exact ids (worker, session, task), then
    /// worker names. An id always wins over a name.
    pub fn resolve(&self, name: &str) -> Option<(Target, String)> {
        if name == "communicator" {
            return Some((Target::Communicator, "communicator".into()));
        }
        if let Some(w) = self.workers.get(&WorkerId(name.into())) {
            return Some((Target::Worker(w.worker.id.clone()), w.worker.name.clone()));
        }
        let sid = SessionId(name.into());
        if self.sessions.contains_key(&sid) {
            return Some((Target::Session(sid), name.into()));
        }
        let tid = TaskId(name.into());
        if self.tasks.contains_key(&tid) {
            return self
                .sessions
                .values()
                .filter(|s| s.info.task.as_ref() == Some(&tid))
                .max_by_key(|s| s.info.started_ms)
                .map(|s| (Target::Session(s.info.id.clone()), name.into()));
        }
        self.workers
            .values()
            .find(|w| w.worker.name == name)
            .map(|w| (Target::Worker(w.worker.id.clone()), w.worker.name.clone()))
    }

    /// Is this name taken by an id or another worker's name?
    fn name_taken(&self, name: &str) -> bool {
        name == "communicator"
            || self.workers.contains_key(&WorkerId(name.into()))
            || self.sessions.contains_key(&SessionId(name.into()))
            || self.tasks.contains_key(&TaskId(name.into()))
            || self.workers.values().any(|w| w.worker.name == name)
    }

    /// The name a newly paired worker gets: its own unless that looks like an id or is taken,
    /// then a `worker-` prefix and a number suffix until it is unique.
    pub fn unique_worker_name(&self, wanted: &str) -> String {
        let wanted = wanted.trim();
        let base = if wanted.is_empty() {
            "worker".to_string()
        } else if looks_like_id(wanted) {
            format!("worker-{wanted}")
        } else {
            wanted.to_string()
        };
        if !self.name_taken(&base) {
            return base;
        }
        (2u32..)
            .map(|n| format!("{base}-{n}"))
            .find(|n| !self.name_taken(n))
            .unwrap_or(base)
    }

    /// The display name of a session's caller, for example `office-pc/s-1a2b3c`.
    pub fn caller_name(&self, worker: &WorkerId, session: &SessionId) -> String {
        let w = self
            .workers
            .get(worker)
            .map(|w| w.worker.name.clone())
            .unwrap_or_else(|| worker.0.clone());
        let task = self.sessions.get(session).and_then(|s| s.info.task.clone());
        match task {
            Some(t) => format!("{w}/{t}"),
            None => format!("{w}/{session}"),
        }
    }

    /// Recompute Working/Ready for a connected worker. Returns the worker if it changed.
    pub fn refresh_worker(&mut self, worker: &WorkerId) -> Option<Worker> {
        let connected = self.conns.contains_key(worker);
        let busy = self.sessions.values().any(|s| {
            &s.info.worker == worker && s.conn.is_some() && s.info.state != SessionState::Ended
        });
        let rec = self.workers.get_mut(worker)?;
        let state = match (connected, busy) {
            (false, _) => WorkerState::Offline,
            (true, true) => WorkerState::Working,
            (true, false) => WorkerState::Ready,
        };
        (rec.worker.state != state).then(|| {
            rec.worker.state = state;
            rec.worker.clone()
        })
    }

    pub fn running_paths(&self, except: &TaskId) -> Vec<&str> {
        self.tasks
            .values()
            .filter(|t| &t.id != except)
            .filter(|t| {
                matches!(
                    t.status,
                    TaskStatus::Working | TaskStatus::NeedsYou | TaskStatus::Paused
                )
            })
            .flat_map(|t| t.owned_paths.iter().map(String::as_str))
            .collect()
    }

    pub fn snapshot(&self, repository: Option<String>) -> Snapshot {
        Snapshot {
            repository,
            workers: self.workers.values().map(|w| w.worker.clone()).collect(),
            pairings: self.pairings.values().map(|p| p.pairing.clone()).collect(),
            tasks: self.tasks.values().cloned().collect(),
            sessions: self.sessions.values().map(|s| s.info.clone()).collect(),
            approvals: self.approvals.values().cloned().collect(),
            plans: self.plans.values().cloned().collect(),
            messages: self.messages.iter().cloned().collect(),
        }
    }

    pub fn new_sess(info: Session, conn: Option<u64>) -> Sess {
        Sess {
            info,
            conn,
            steps: VecDeque::new(),
            screen: broadcast::channel(256).0,
        }
    }
}

/// Names shaped like the broker's ids (`w-`, `t-`, `s-`) are never worker names.
pub fn looks_like_id(name: &str) -> bool {
    ["w-", "t-", "s-"].iter().any(|p| name.starts_with(p))
}

/// The one normalizer for owned paths (plans and own sessions): repo-relative only. Refuses
/// empty paths, absolute paths, `~` and `..`; drops `.` segments and duplicate slashes.
pub fn normalize_path(p: &str) -> Result<String, String> {
    if p.starts_with('/') || p.starts_with('~') || p.contains('\\') || p.contains('\0') {
        return Err(format!("{p:?} is not a path inside the repository"));
    }
    let mut parts = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => return Err(format!("{p:?} leaves the repository (..)")),
            s => parts.push(s),
        }
    }
    if parts.is_empty() {
        return Err(format!("{p:?} is empty: name a file or folder"));
    }
    Ok(parts.join("/"))
}

/// Two owned paths overlap when one is the other or contains it, compared by segment. A path
/// that does not normalize (an old record) is treated as overlapping everything.
pub fn overlaps(a: &str, b: &str) -> bool {
    let (Ok(a), Ok(b)) = (normalize_path(a), normalize_path(b)) else {
        return true;
    };
    let (a, b): (Vec<&str>, Vec<&str>) = (a.split('/').collect(), b.split('/').collect());
    let n = a.len().min(b.len());
    a[..n] == b[..n]
}

#[cfg(test)]
mod tests {
    use super::{normalize_path, overlaps};

    #[test]
    fn path_overlap() {
        assert!(overlaps("src", "src/a.rs"));
        assert!(overlaps("src/", "src"));
        assert!(overlaps("./src", "src"));
        assert!(overlaps("src//a.rs", "src/./a.rs"));
        assert!(!overlaps("src", "srcx"));
        assert!(!overlaps("web/a", "web/b"));
    }

    #[test]
    fn paths_stay_in_the_repository() {
        assert_eq!(normalize_path("./src//a.rs/").as_deref(), Ok("src/a.rs"));
        for bad in ["", ".", "./", "/etc", "~/.ssh", "../x", "src/../src"] {
            assert!(normalize_path(bad).is_err(), "{bad}");
        }
    }
}
