//! The relay: worker frames in, screens to browsers, input and messages to workers.
//!
//! Session binding (T-06): every `session` in a worker frame must be bound to the connection the
//! frame came on. Otherwise the frame is dropped and audited. A frame never names its sender: the
//! worker id comes from the connection.

use axum::Extension;
use axum::extract::ws::{Message as WsMsg, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use muster_proto::api::{
    Approval, ApprovalState, Live, Message, Session, SessionState, Task, TaskKind, TaskStatus,
};
use muster_proto::worker::{BrokerMsg, Outcome, StartSession, WorkerMsg};
use muster_proto::{Agent, MAX_FRAME, MAX_SCREEN_CHUNK, MessageId, SessionId, TaskId, WorkerId};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;

use crate::policy::{self, Action, Caller};
use crate::state::{Queued, STEPS_KEPT, State as St, Target, normalize_path, overlaps};
use crate::{Broker, db, new_id, now_ms, random_hex};

fn session_of(msg: &WorkerMsg) -> Option<&SessionId> {
    match msg {
        WorkerMsg::Hello { .. } | WorkerMsg::Proof { .. } => None,
        WorkerMsg::SessionStarted { session }
        | WorkerMsg::Event { session, .. }
        | WorkerMsg::Screen { session, .. }
        | WorkerMsg::PermissionAsk { session, .. }
        | WorkerMsg::PermissionAnsweredInTab { session, .. }
        | WorkerMsg::OwnSession { session, .. }
        | WorkerMsg::OwnedPaths { session, .. }
        | WorkerMsg::Say { session, .. }
        | WorkerMsg::ListWorkers { session, .. }
        | WorkerMsg::Pushed { session, .. }
        | WorkerMsg::SessionEnded { session, .. }
        | WorkerMsg::AttachControl { session, .. } => Some(session),
    }
}

async fn send(tx: Option<mpsc::Sender<BrokerMsg>>, msg: BrokerMsg) -> bool {
    match tx {
        Some(tx) => tx.send(msg).await.is_ok(),
        None => false,
    }
}

impl Broker {
    pub(crate) async fn handle_frame(&self, worker: &WorkerId, conn: u64, msg: WorkerMsg) {
        let Some(session) = session_of(&msg).cloned() else {
            return self
                .drop_frame(worker, "-", "handshake frame after welcome")
                .await;
        };
        let accepted = {
            let st = self.state();
            match &msg {
                // Re-bind after a reconnect: only this worker's own, unfinished session.
                WorkerMsg::SessionStarted { .. } => st.sessions.get(&session).is_some_and(|s| {
                    &s.info.worker == worker && s.info.state != SessionState::Ended
                }),
                // Registers a new session id on this connection: `s-` form, never an id or
                // name that already means something else.
                WorkerMsg::OwnSession { .. } => own_session_id_ok(&st, &session),
                _ => st.bound(&session, worker, conn),
            }
        };
        if !accepted {
            return self
                .drop_frame(worker, &session.0, "session not bound to this connection")
                .await;
        }

        match msg {
            WorkerMsg::Hello { .. } | WorkerMsg::Proof { .. } => {}
            WorkerMsg::SessionStarted { session } => {
                self.session_started(worker, conn, &session).await
            }
            WorkerMsg::Event { session, event } => {
                {
                    let mut st = self.state();
                    if let Some(s) = st.sessions.get_mut(&session) {
                        s.steps.push_back(event.clone());
                        if s.steps.len() > STEPS_KEPT {
                            s.steps.pop_front();
                        }
                    }
                }
                self.live(Live::Step {
                    session,
                    step: event,
                });
            }
            WorkerMsg::AttachControl { session, taken } => {
                let s = {
                    let mut st = self.state();
                    st.sessions.get_mut(&session).map(|s| {
                        s.info.controlled = taken;
                        s.info.clone()
                    })
                };
                let action = if taken {
                    "session.control.take"
                } else {
                    "session.control.release"
                };
                self.record_detail(&worker.0, action, &session.0, "from=attach".into())
                    .await;
                if let Some(s) = s {
                    self.live(Live::Session(s));
                }
            }
            WorkerMsg::Screen { session, data } => {
                let bytes = match B64.decode(&data) {
                    Ok(b) if b.len() <= MAX_SCREEN_CHUNK => b,
                    _ => {
                        return self
                            .drop_frame(worker, &session.0, "screen chunk too large or not base64")
                            .await;
                    }
                };
                if let Some(s) = self.state().sessions.get(&session) {
                    let _ = s.screen.send(bytes);
                }
            }
            WorkerMsg::PermissionAsk {
                session,
                approval,
                tool,
                summary,
            } => {
                let made = {
                    let mut st = self.state();
                    if st.approvals.contains_key(&approval) {
                        None
                    } else {
                        let task = st.sessions.get(&session).and_then(|s| s.info.task.clone());
                        let a = Approval {
                            id: approval.clone(),
                            session: session.clone(),
                            task: task.clone(),
                            worker: worker.clone(),
                            tool,
                            summary,
                            state: ApprovalState::Open,
                            decided_in: None,
                        };
                        st.approvals.insert(approval.clone(), a.clone());
                        let asked = task.as_ref().map(|t| st.approvals_for(t));
                        let s = set_session_state(&mut st, &session, SessionState::NeedsYou);
                        let t =
                            task.and_then(|t| set_live_status(&mut st, &t, TaskStatus::NeedsYou));
                        Some((a, s, t, asked))
                    }
                };
                let Some((a, s, t, asked)) = made else {
                    return self
                        .drop_frame(worker, &approval.0, "approval id already used")
                        .await;
                };
                self.save(db::APPROVAL, &a.id.0, &a).await;
                let detail = match (&a.task, asked) {
                    (Some(t), Some(n)) => format!("task={t} approvals={n}"),
                    _ => "own".into(),
                };
                self.record_detail(&worker.0, "approval.ask", &a.id.0, detail)
                    .await;
                self.live(Live::Approval(a));
                self.publish(s, t).await;
            }
            WorkerMsg::PermissionAnsweredInTab {
                session,
                approval,
                allowed,
            } => {
                let done = {
                    let mut st = self.state();
                    match st.approvals.get_mut(&approval) {
                        Some(a) if a.session == session && a.state == ApprovalState::Open => {
                            a.state = if allowed {
                                ApprovalState::Approved
                            } else {
                                ApprovalState::Denied
                            };
                            a.decided_in = Some("tab".into());
                            let a = a.clone();
                            let s = set_session_state(&mut st, &session, SessionState::Working);
                            let t = a
                                .task
                                .clone()
                                .and_then(|t| set_live_status(&mut st, &t, TaskStatus::Working));
                            Ok((a, s, t))
                        }
                        Some(a) if a.session == session => Err(true),
                        _ => Err(false),
                    }
                };
                let (a, s, t) = match done {
                    Ok(x) => x,
                    // The website answered first: whichever answers first wins.
                    Err(true) => {
                        return self
                            .record(
                                &worker.0,
                                "approval.late_answer",
                                &approval.0,
                                "kept",
                                Some("approval.first-answer-wins"),
                            )
                            .await;
                    }
                    Err(false) => {
                        return self
                            .drop_frame(worker, &approval.0, "approval not of this session")
                            .await;
                    }
                };
                self.save(db::APPROVAL, &a.id.0, &a).await;
                self.record(&worker.0, "approval.answered_in_tab", &a.id.0, "kept", None)
                    .await;
                self.live(Live::Approval(a));
                self.publish(s, t).await;
            }
            WorkerMsg::OwnSession {
                session,
                title,
                paths,
            } => self.own_session(worker, conn, session, title, paths).await,
            WorkerMsg::OwnedPaths { session, paths } => {
                let task = {
                    let mut st = self.state();
                    let tid = st.sessions.get(&session).and_then(|s| s.info.task.clone());
                    let own = tid
                        .as_ref()
                        .and_then(|t| st.tasks.get(t))
                        .filter(|t| t.kind == TaskKind::OwnSession && !crate::git::ended(t.status));
                    match own {
                        // Planned tasks keep the paths the person approved.
                        None => Err("owned paths are only for an own session".to_string()),
                        Some(t) => {
                            let tid = t.id.clone();
                            checked_paths(&st, &tid, &paths).map(|new| {
                                st.tasks.get_mut(&tid).map(|t| {
                                    for p in new {
                                        if !t.owned_paths.contains(&p) {
                                            t.owned_paths.push(p);
                                        }
                                    }
                                    t.clone()
                                })
                            })
                        }
                    }
                };
                match task {
                    Ok(Some(t)) => {
                        self.save(db::TASK, &t.id.0, &t).await;
                        self.live(Live::Task(t));
                    }
                    Ok(None) => {}
                    Err(why) => return self.drop_frame(worker, &session.0, &why).await,
                }
            }
            WorkerMsg::Say { session, to, text } => {
                self.peer_say(worker, &session, &to, &text).await
            }
            WorkerMsg::ListWorkers { session, id } => self.peer_list(worker, &session, id).await,
            WorkerMsg::Pushed {
                session,
                head,
                summary,
            } => self.pushed(&session, &head, &summary).await,
            WorkerMsg::SessionEnded { session, outcome } => {
                self.session_ended(worker, &session, outcome).await
            }
        }
    }

    async fn drop_frame(&self, worker: &WorkerId, target: &str, why: &str) {
        tracing::warn!("dropped frame from {worker} for {target}: {why}");
        self.record(
            &worker.0,
            "frame.dropped",
            target,
            "kept",
            Some("session-binding"),
        )
        .await;
    }

    /// Save and publish a changed session and task.
    async fn publish(&self, session: Option<Session>, task: Option<Task>) {
        if let Some(s) = session {
            self.live(Live::Session(s));
        }
        if let Some(t) = task {
            self.save(db::TASK, &t.id.0, &t).await;
            self.live(Live::Task(t));
        }
    }

    async fn publish_worker(&self, worker: &WorkerId) {
        let w = self.state().refresh_worker(worker);
        if let Some(w) = w {
            self.live(Live::Worker(w));
        }
    }

    async fn session_started(&self, worker: &WorkerId, conn: u64, session: &SessionId) {
        let (s, t) = {
            let mut st = self.state();
            if let Some(s) = st.sessions.get_mut(session) {
                s.conn = Some(conn);
            }
            let s = set_session_state(&mut st, session, SessionState::Working);
            let task = st.sessions.get(session).and_then(|s| s.info.task.clone());
            let task = task.filter(|t| {
                !st.paused_by_person.contains(t)
                    && !st
                        .tasks
                        .get(t)
                        .is_some_and(|t| settled(t) || crate::git::ended(t.status))
            });
            let t = task.and_then(|t| set_task_status(&mut st, &t, TaskStatus::Working));
            (s, t)
        };
        self.record(&worker.0, "session.bind", &session.0, "kept", None)
            .await;
        if let Some(t) = &t {
            self.prepare_git(&t.id).await;
        }
        self.publish(s, t).await;
        self.publish_worker(worker).await;
        self.flush_queue(worker, session).await;
    }

    async fn own_session(
        &self,
        worker: &WorkerId,
        conn: u64,
        session: SessionId,
        title: String,
        paths: Vec<String>,
    ) {
        let checked = {
            let st = self.state();
            checked_paths(&st, &TaskId(String::new()), &paths)
        };
        let paths = match checked {
            Ok(p) => p,
            Err(why) => return self.drop_frame(worker, &session.0, &why).await,
        };
        let (task, sess, tx) = {
            let mut st = self.state();
            let id = fresh_task_id(&st);
            let task = Task {
                id: id.clone(),
                title: title.clone(),
                goal: title,
                kind: TaskKind::OwnSession,
                status: TaskStatus::Working,
                worker: Some(worker.clone()),
                agent: Agent::Claude,
                branch: id.branch(),
                owned_paths: paths,
                pull_request: None,
                reason: None,
                plan: None,
            };
            st.tasks.insert(id.clone(), task.clone());
            let info = Session {
                id: session.clone(),
                task: Some(id),
                worker: worker.clone(),
                parent: None,
                communicator: false,
                state: SessionState::Working,
                controlled: false,
                started_ms: now_ms(),
            };
            st.sessions
                .insert(session.clone(), St::new_sess(info.clone(), Some(conn)));
            let tx = st.conns.get(worker).map(|c| c.tx.clone());
            (task, info, tx)
        };
        let secret = self.new_secret(&task.id).await;
        self.prepare_git(&task.id).await;
        self.save(db::TASK, &task.id.0, &task).await;
        self.record(&worker.0, "task.own_session", &task.id.0, "kept", None)
            .await;
        self.live(Live::Task(task.clone()));
        self.live(Live::Session(sess));
        self.publish_worker(worker).await;
        send(
            tx.clone(),
            BrokerMsg::OwnSessionTask {
                session: session.clone(),
                task: task.id,
            },
        )
        .await;
        send(
            tx,
            BrokerMsg::OwnSessionGit {
                session: session.clone(),
                git_url: self.git_url(&secret),
            },
        )
        .await;
        self.flush_queue(worker, &session).await;
    }

    async fn pushed(&self, session: &SessionId, head: &str, summary: &str) {
        let task = {
            let st = self.state();
            let tid = st.sessions.get(session).and_then(|s| s.info.task.clone());
            tid.and_then(|t| st.tasks.get(&t).cloned())
        };
        let Some(task) = task else { return };
        if crate::git::ended(task.status) {
            // A stopped task stays stopped: no pull request after the person's stop.
            return self
                .record(
                    "broker",
                    "pull_request.refused",
                    &task.id.0,
                    "kept",
                    Some("task.ended"),
                )
                .await;
        }
        if task.pull_request.is_some() {
            // The pull request follows its branch; a later push needs no new one.
            return self
                .record("broker", "pull_request.update", &task.id.0, "kept", None)
                .await;
        }
        match self.0.forge.open_pull_request(&task, head, summary).await {
            Ok(pr) => {
                let t = {
                    let mut st = self.state();
                    st.tasks.get_mut(&task.id).map(|t| {
                        t.pull_request = Some(pr.clone());
                        t.status = TaskStatus::Ready;
                        t.clone()
                    })
                };
                self.record("broker", "pull_request.open", &task.id.0, "kept", None)
                    .await;
                if let Some(t) = &t {
                    self.note_task(t);
                }
                self.publish(None, t).await;
            }
            Err(e) => {
                tracing::error!("opening the pull request for {}: {e}", task.id);
                self.record("broker", "pull_request.failed", &task.id.0, "kept", None)
                    .await;
            }
        }
    }

    async fn session_ended(&self, worker: &WorkerId, session: &SessionId, outcome: Outcome) {
        let (s, t, tid, asked) = {
            let mut st = self.state();
            let s = set_session_state(&mut st, session, SessionState::Ended);
            if let Some(x) = st.sessions.get_mut(session) {
                x.conn = None;
                x.info.controlled = false;
            }
            let tid = st.sessions.get(session).and_then(|s| s.info.task.clone());
            let t = tid.clone().and_then(|tid| {
                let task = st.tasks.get(&tid)?;
                // A task whose pull request is open or merged keeps that status: closing the
                // worker's tab afterwards does not make it stopped.
                if settled(task) || crate::git::ended(task.status) {
                    return None;
                }
                let before = task.status;
                let status = match outcome {
                    Outcome::Failed => TaskStatus::Failed,
                    Outcome::Stopped => TaskStatus::Stopped,
                    Outcome::Done if task.pull_request.is_some() => TaskStatus::Ready,
                    Outcome::Done => TaskStatus::Failed,
                };
                set_task_status(&mut st, &tid, status).map(|t| (t, before))
            });
            let asked = tid.as_ref().map(|t| st.approvals_for(t));
            (s, t, tid, asked)
        };
        match (&tid, asked) {
            (Some(t), Some(n)) => {
                self.record_detail(
                    &worker.0,
                    "session.end",
                    &session.0,
                    format!("task={t} approvals={n}"),
                )
                .await
            }
            _ => {
                self.record(&worker.0, "session.end", &session.0, "kept", None)
                    .await
            }
        }
        self.revoke_leases(crate::lease::Which::Session(session), "session.end")
            .await;
        if let Some(tid) = &tid {
            self.end_git(tid).await;
        }
        let t = t.map(|(t, before)| {
            if t.status != before {
                self.note_task(&t);
            }
            t
        });
        self.publish(s, t).await;
        self.publish_worker(worker).await;
        self.start_queued().await;
    }

    pub(crate) async fn new_secret(&self, task: &TaskId) -> String {
        let secret = random_hex(32);
        {
            let mut st = self.state();
            st.secrets.insert(secret.clone(), task.clone());
            st.task_secret.insert(task.clone(), secret.clone());
        }
        let rec = crate::state::SecretRec {
            secret: secret.clone(),
            task: task.clone(),
        };
        self.save(db::SECRET, &secret, &rec).await;
        secret
    }

    /// Create a queued task (from an approved plan) with its Git proxy secret. An empty id gets
    /// a fresh one; a retry brings its own (`<first attempt>-<n>`).
    pub(crate) async fn add_task(&self, mut task: Task) -> Task {
        if task.id.0.is_empty() {
            let st = self.state();
            task.id = fresh_task_id(&st);
        }
        task.branch = task.id.branch();
        self.state().tasks.insert(task.id.clone(), task.clone());
        self.new_secret(&task.id).await;
        self.save(db::TASK, &task.id.0, &task).await;
        self.live(Live::Task(task.clone()));
        task
    }

    /// Start every queued task whose worker is connected and whose paths are free.
    pub(crate) async fn start_queued(&self) {
        let starts = {
            let mut st = self.state();
            let queued: Vec<TaskId> = st
                .tasks
                .values()
                .filter(|t| t.status == TaskStatus::Queued)
                .map(|t| t.id.clone())
                .collect();
            let mut starts = Vec::new();
            for tid in queued {
                let Some(task) = st.tasks.get(&tid).cloned() else {
                    continue;
                };
                let Some(worker) = task.worker.clone() else {
                    continue;
                };
                let Some(conn) = st.conns.get(&worker).map(|c| (c.id, c.tx.clone())) else {
                    continue;
                };
                let busy = st.running_paths(&tid);
                if task
                    .owned_paths
                    .iter()
                    .any(|p| busy.iter().any(|b| overlaps(p, b)))
                {
                    continue;
                }
                let sid = loop {
                    let id = SessionId(new_id("s"));
                    if !st.sessions.contains_key(&id) {
                        break id;
                    }
                };
                let info = Session {
                    id: sid.clone(),
                    task: Some(tid.clone()),
                    worker: worker.clone(),
                    parent: None,
                    communicator: false,
                    state: SessionState::Starting,
                    controlled: false,
                    started_ms: now_ms(),
                };
                st.sessions
                    .insert(sid.clone(), St::new_sess(info.clone(), Some(conn.0)));
                let t = set_task_status(&mut st, &tid, TaskStatus::Working);
                let context = st
                    .workers
                    .get(&worker)
                    .and_then(|w| w.worker.context.clone());
                let secret = st.task_secret.get(&tid).cloned().unwrap_or_default();
                let prompt = match context {
                    Some(c) if !c.is_empty() => format!("{c}\n\n{}", task.goal),
                    _ => task.goal.clone(),
                };
                let login = st
                    .workers
                    .get(&worker)
                    .map(|w| w.worker.agent_login)
                    .unwrap_or_default();
                let (lease, lease_env) = self.lease_for(login, &sid, &tid, &worker);
                let lent = match (&lease, &lease_env) {
                    (Some(_), _) => Some("proxy"),
                    (None, Some(_)) => Some("env"),
                    _ => None,
                };
                let start = BrokerMsg::StartSession(StartSession {
                    session: sid,
                    task: tid.clone(),
                    parent: None,
                    title: task.title.clone(),
                    prompt,
                    git_url: self.git_url(&secret),
                    base: "main".into(),
                    owned_paths: task.owned_paths.clone(),
                    lease,
                    lease_env,
                });
                starts.push((worker, info, t, conn.1, start, tid, lent));
            }
            starts
        };
        for (worker, info, t, tx, start, tid, lent) in starts {
            self.prepare_git(&tid).await;
            self.record("broker", "session.start", &info.id.0, "kept", None)
                .await;
            if let Some(mode) = lent {
                self.record_detail(
                    "broker",
                    "lease.issue",
                    &info.id.0,
                    format!("task={tid} worker={worker} mode={mode}"),
                )
                .await;
            }
            self.publish(Some(info), t).await;
            self.publish_worker(&worker).await;
            send(Some(tx), start).await;
        }
    }

    /// A peer call from a session (R-13): the broker sets the caller, checks the policy, audits
    /// one line with the rule, then relays.
    async fn peer_say(&self, worker: &WorkerId, session: &SessionId, to: &str, text: &str) {
        let (from, target) = {
            let st = self.state();
            (st.caller_name(worker, session), st.resolve(to))
        };
        let decision = policy::peer();
        let Some((target, display)) = target else {
            self.record(&from, "peer.say", to, "kept", Some("peer.unknown-target"))
                .await;
            return;
        };
        self.record(
            &from,
            "peer.say",
            &display,
            "passes through",
            Some(decision.rule),
        )
        .await;
        if decision.allow {
            self.deliver(&from, target, &display, text).await;
        }
    }

    /// A session asks for the other workers (peer tool `list_workers`). The same policy as a
    /// peer message: the broker sets the caller, audits one line, then answers on the session's
    /// connection. Names and roles are set by people or workers: untrusted text. A worker's
    /// context is only for its own sessions (ADR-023) and is not listed.
    async fn peer_list(&self, worker: &WorkerId, session: &SessionId, id: u64) {
        let decision = policy::peer();
        let (from, tx, list) = {
            let st = self.state();
            let list: Vec<_> = st
                .workers
                .values()
                .map(|w| {
                    let running = st
                        .sessions
                        .values()
                        .filter(|s| {
                            s.info.worker == w.worker.id
                                && !s.info.communicator
                                && s.info.state != SessionState::Ended
                        })
                        .count();
                    serde_json::json!({
                        "name": w.worker.name,
                        "you": &w.worker.id == worker,
                        "state": w.worker.state,
                        "role": w.worker.role,
                        "running_sessions": running,
                    })
                })
                .collect();
            (
                st.caller_name(worker, session),
                st.session_tx(session),
                list,
            )
        };
        let shown = if decision.allow {
            "passes through"
        } else {
            "kept"
        };
        self.record(
            &from,
            "peer.list_workers",
            "workers",
            shown,
            Some(decision.rule),
        )
        .await;
        let (ok, text) = if decision.allow {
            let list = serde_json::Value::Array(list).to_string();
            (true, crate::mcp::wrap_untrusted("workers", None, &list))
        } else {
            (
                false,
                "Calls between workers are turned off in Settings, Policy.".into(),
            )
        };
        send(
            tx,
            BrokerMsg::Workers {
                session: session.clone(),
                id,
                ok,
                text,
            },
        )
        .await;
    }

    /// Record a message and send it, or queue it while the target is away (F-4).
    pub(crate) async fn deliver(
        &self,
        from: &str,
        target: Target,
        display: &str,
        text: &str,
    ) -> Message {
        let mut msg = Message {
            id: MessageId(new_id("m")),
            from: from.into(),
            to: display.into(),
            text: text.into(),
            queued: false,
            at_ms: now_ms(),
        };
        let (worker, session) = match &target {
            Target::Communicator => {
                self.state().add_message(msg.clone());
                self.save_message(&msg).await;
                self.live(Live::Message(msg.clone()));
                self.0
                    .communicator
                    .hear(self.clone(), from.into(), text.into());
                return msg;
            }
            Target::Session(s) => {
                let w = self.state().sessions.get(s).map(|x| x.info.worker.clone());
                (w, Some(s.clone()))
            }
            Target::Worker(w) => (Some(w.clone()), self.state().live_session_of(w)),
        };
        let tx = session.as_ref().and_then(|s| self.state().session_tx(s));
        let sent = match (&session, tx) {
            (Some(s), Some(tx)) => {
                send(
                    Some(tx),
                    BrokerMsg::Deliver {
                        session: s.clone(),
                        from: from.into(),
                        text: text.into(),
                    },
                )
                .await
            }
            _ => false,
        };
        let mut wake = None;
        if !sent && let Some(worker) = worker {
            msg.queued = true;
            if matches!(target, Target::Worker(_)) && self.is_idle_online(&worker) {
                wake = Some(worker.clone());
            }
            let q = Queued {
                message: msg.id.clone(),
                worker,
                session: match target {
                    Target::Session(s) => Some(s),
                    _ => None,
                },
                from: from.into(),
                text: text.into(),
            };
            self.save(db::QUEUED, &q.message.0, &q).await;
            self.state().queue.push(q);
        }
        self.state().add_message(msg.clone());
        self.save_message(&msg).await;
        self.live(Live::Message(msg.clone()));
        if let Some(worker) = wake {
            self.start_message_session(worker, from).await;
        }
        msg
    }

    /// Online, no live session, and no task of its own waiting or starting.
    fn is_idle_online(&self, worker: &WorkerId) -> bool {
        let st = self.state();
        st.conns.contains_key(worker)
            && st.live_session_of(worker).is_none()
            && !st.tasks.values().any(|t| {
                t.worker.as_ref() == Some(worker)
                    && matches!(t.status, TaskStatus::Queued | TaskStatus::Working)
            })
    }

    /// A message to an idle worker starts a short session for it; the queued message is
    /// delivered when the session binds. It owns no paths, so it can read and reply, not change.
    async fn start_message_session(&self, worker: WorkerId, from: &str) {
        self.add_task(Task {
            id: TaskId(String::new()),
            // A peer's `from` is `worker/task`; the title names the worker.
            title: format!("Message from {}", from.split('/').next().unwrap_or(from)),
            goal: "A message for you follows. Act on it and reply with the send tool. \
                   This task owns no files."
                .into(),
            kind: TaskKind::Planned,
            status: TaskStatus::Queued,
            worker: Some(worker),
            agent: Agent::Claude,
            branch: String::new(),
            owned_paths: Vec::new(),
            pull_request: None,
            reason: Some("A message arrived while the worker had no session.".into()),
            plan: None,
        })
        .await;
        self.start_queued().await;
    }

    /// Deliver messages queued for this session, or for its worker, now that it is bound.
    async fn flush_queue(&self, worker: &WorkerId, session: &SessionId) {
        let (due, tx) = {
            let mut st = self.state();
            let (due, keep): (Vec<Queued>, Vec<Queued>) =
                std::mem::take(&mut st.queue).into_iter().partition(|q| {
                    &q.worker == worker && q.session.as_ref().is_none_or(|s| s == session)
                });
            st.queue = keep;
            (due, st.session_tx(session))
        };
        for q in due {
            let ok = send(
                tx.clone(),
                BrokerMsg::Deliver {
                    session: session.clone(),
                    from: q.from.clone(),
                    text: q.text.clone(),
                },
            )
            .await;
            if !ok {
                self.state().queue.push(q);
                continue;
            }
            self.unsave(db::QUEUED, &q.message.0).await;
            let msg = {
                let mut st = self.state();
                st.messages.iter_mut().find(|m| m.id == q.message).map(|m| {
                    m.queued = false;
                    m.clone()
                })
            };
            if let Some(m) = msg {
                self.save_message(&m).await;
                self.live(Live::Message(m));
            }
            self.record(
                &q.from,
                "message.deliver",
                &session.0,
                "passes through",
                None,
            )
            .await;
        }
    }
}

pub(crate) fn fresh_task_id(st: &St) -> TaskId {
    loop {
        let id = TaskId(new_id("t"));
        if !st.tasks.contains_key(&id) {
            return id;
        }
    }
}

/// [`set_task_status`] for a worker's report (working, needs you): an ended task stays ended.
fn set_live_status(st: &mut St, t: &TaskId, status: TaskStatus) -> Option<Task> {
    if st.paused_by_person.contains(t)
        || st.tasks.get(t).is_some_and(|x| crate::git::ended(x.status))
    {
        return None;
    }
    set_task_status(st, t, status)
}

/// An own session's id as the worker chose it: `s-` and up to 32 letters or digits, and not a
/// session, task or worker id or a worker name already.
fn own_session_id_ok(st: &St, s: &SessionId) -> bool {
    let well_formed = s.0.strip_prefix("s-").is_some_and(|r| {
        !r.is_empty() && r.len() <= 32 && r.chars().all(|c| c.is_ascii_alphanumeric())
    });
    well_formed
        && !st.sessions.contains_key(s)
        && !st.tasks.contains_key(&TaskId(s.0.clone()))
        && !st.workers.contains_key(&WorkerId(s.0.clone()))
        && !st.workers.values().any(|w| w.worker.name == s.0)
}

/// Paths a worker reports for an own session, checked like a plan's: normalized, inside the
/// repository, and not overlapping a running task other than `task`.
fn checked_paths(st: &St, task: &TaskId, paths: &[String]) -> Result<Vec<String>, String> {
    let running = st.running_paths(task);
    paths
        .iter()
        .map(|p| {
            let p = normalize_path(p)?;
            match running.iter().find(|q| overlaps(&p, q)) {
                Some(q) => Err(format!("{p} overlaps {q}, which a running task owns")),
                None => Ok(p),
            }
        })
        .collect()
}

pub(crate) fn set_session_state(
    st: &mut St,
    s: &SessionId,
    state: SessionState,
) -> Option<Session> {
    let x = st.sessions.get_mut(s)?;
    x.info.state = state;
    Some(x.info.clone())
}

/// A task whose pull request is open (Ready) or merged: a later session end, reconnect or
/// disconnect leaves its status alone.
pub(crate) fn settled(t: &Task) -> bool {
    t.status == TaskStatus::Merged || (t.status == TaskStatus::Ready && t.pull_request.is_some())
}

pub(crate) fn set_task_status(st: &mut St, t: &TaskId, status: TaskStatus) -> Option<Task> {
    let x = st.tasks.get_mut(t)?;
    x.status = status;
    Some(x.clone())
}

/// WS `/api/sessions/{id}/screen`: pty bytes out; bytes in only while the session is controlled
/// and the caller is the person (F-9).
pub(crate) async fn screen_ws(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !b.own_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let session = SessionId(id);
    let Some(rx) = b
        .state()
        .sessions
        .get(&session)
        .map(|s| s.screen.subscribe())
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ws.max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_upgrade(move |socket| async move { b.run_screen(socket, session, caller, rx).await })
}

impl Broker {
    async fn run_screen(
        self,
        mut ws: WebSocket,
        session: SessionId,
        caller: Caller,
        mut rx: tokio::sync::broadcast::Receiver<Vec<u8>>,
    ) {
        let tx = self.state().session_tx(&session);
        send(
            tx,
            BrokerMsg::Snapshot {
                session: session.clone(),
            },
        )
        .await;
        loop {
            tokio::select! {
                out = rx.recv() => match out {
                    Ok(bytes) => {
                        if ws.send(WsMsg::Binary(bytes.into())).await.is_err() {
                            break;
                        }
                    }
                    // Too slow: ask for a fresh snapshot instead of drawing a broken screen.
                    Err(RecvError::Lagged(_)) => {
                        let tx = self.state().session_tx(&session);
                        send(tx, BrokerMsg::Snapshot { session: session.clone() }).await;
                    }
                    Err(RecvError::Closed) => break,
                },
                inp = ws.recv() => match inp {
                    Some(Ok(WsMsg::Binary(data))) => self.screen_input(&session, caller, &data).await,
                    Some(Ok(WsMsg::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                },
            }
        }
    }

    async fn screen_input(&self, session: &SessionId, caller: Caller, data: &[u8]) {
        let tx = {
            let st = self.state();
            let controlled = st.sessions.get(session).is_some_and(|s| s.info.controlled);
            if !controlled || !policy::api(caller, Action::Control).allow {
                None
            } else {
                st.session_tx(session)
            }
        };
        let Some(tx) = tx else { return };
        for chunk in data.chunks(MAX_SCREEN_CHUNK) {
            let msg = BrokerMsg::Input {
                session: session.clone(),
                data: B64.encode(chunk),
            };
            if tx.send(msg).await.is_err() {
                return;
            }
        }
    }
}
