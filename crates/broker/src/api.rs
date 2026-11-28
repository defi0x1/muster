//! The browser API under `/api` (docs/engineering/contract.md, "Browser API").
//!
//! Callers: the person (cookie from sign-in) or the communicator (bearer token). Every non-GET
//! needs `x-muster: 1`. Every decision goes through [`policy::api`]; denials are audited.

use std::convert::Infallible;

use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{any, get, post, put};
use axum::{Extension, Json, Router};
use futures_util::Stream;
use muster_proto::api::{
    ApiError, Approval, ApprovalState, AuditEvent, Control, Decide, Live, Me, Message, Plan,
    PlanState, PlanTask, Say, Session, SessionState, Snapshot, Step, Task, TaskKind, TaskStatus,
    VaultPut, VaultStatus, Worker, WorkerSettings,
};
use muster_proto::worker::BrokerMsg;
use muster_proto::{Agent, ApprovalId, MAX_SCREEN_CHUNK, PlanId, SessionId, TaskId, WorkerId};
use serde::Deserialize;

use crate::forge::{Merged, SignIn};
use crate::policy::{self, Action, Caller};
use crate::relay::{screen_ws, set_task_status};
use crate::state::{Target, normalize_path, overlaps};
use crate::{Broker, db, new_id, now_ms, random_hex, registry, setup, web};

const COOKIE: &str = "muster_session";

pub fn router(b: Broker) -> Router {
    let open = Router::new()
        .route("/api/health", get(health))
        .route("/api/me", get(me))
        .route("/api/auth/github", get(auth_start))
        .route("/api/auth/github/callback", get(auth_callback));
    let guarded = Router::new()
        .route("/api/snapshot", get(snapshot))
        .route("/api/live", get(live))
        .route("/api/say", post(say))
        .route("/api/pairings/{id}/confirm", post(pairing_confirm))
        .route("/api/pairings/{id}/reject", post(pairing_reject))
        .route("/api/plans/{id}/approve", post(plan_approve))
        .route("/api/plans/{id}/reject", post(plan_reject))
        .route("/api/approvals/{id}", post(approval_decide))
        .route("/api/tasks/{id}/stop", post(task_stop))
        .route("/api/tasks/{id}/retry", post(task_retry))
        .route("/api/tasks/{id}/pause", post(task_pause))
        .route("/api/tasks/{id}/resume", post(task_resume))
        .route("/api/tasks/{id}/merge", post(task_merge))
        .route("/api/workers/{id}/settings", put(worker_settings))
        .route("/api/sessions/{id}/steps", get(session_steps))
        .route("/api/sessions/{id}/control", post(session_control))
        .route("/api/sessions/{id}/screen", get(screen_ws))
        .route("/api/audit", get(audit))
        .route("/api/vault", get(vault_get))
        .route("/api/vault/claude", put(vault_put))
        .route("/api/c/workers", get(c_workers))
        .route("/api/c/tasks", get(c_tasks))
        .route("/api/c/plans", post(c_plan))
        .route("/api/c/send", post(c_send))
        .route("/forge/pulls/{n}", get(pull_page))
        .route_layer(middleware::from_fn_with_state(b.clone(), authenticate));
    // Creating the GitHub App needs the signed-in person (the cookie), not a bare visit.
    let setup = Router::new()
        .route("/setup/github", get(setup::page))
        .route("/setup/github/callback", get(setup::callback))
        .route_layer(middleware::from_fn_with_state(b.clone(), signed_in));
    // No request-tracing layer here: `/git/{secret}/...` paths carry task secrets.
    let git = match b.0.git.get() {
        Some(proxy) => proxy.clone().router(),
        None => Router::new().route("/git/{secret}/{*rest}", any(git_unavailable)),
    };
    let forge = b.0.forge.routes();
    Router::new()
        .merge(open)
        .merge(guarded)
        .merge(setup)
        .layer(middleware::from_fn(csrf))
        .route("/worker", get(registry::worker_ws))
        // The credential proxy (ADR-026): its own bearer check, no cookie, no x-muster.
        .route("/lease/anthropic", any(crate::lease::proxy))
        .route("/lease/anthropic/{*rest}", any(crate::lease::proxy))
        .fallback(web::static_file)
        .with_state(b.clone())
        .merge(git)
        .merge(forge)
        // Every route, the Git proxy and the forge included (DNS rebinding).
        .layer(middleware::from_fn_with_state(b, host_check))
}

/// Only `Host: 127.0.0.1:<port>` or `localhost:<port>` is served; anything else is a page
/// on another name that resolved to this computer (DNS rebinding). 421 Misdirected Request.
async fn host_check(State(b): State<Broker>, req: Request, next: Next) -> Response {
    let port = b.port();
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .or_else(|| req.uri().authority().map(|a| a.as_str()));
    let ok =
        host.is_some_and(|h| h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}"));
    if !ok {
        b.record(
            "unknown",
            "http.refused",
            host.unwrap_or("-"),
            "kept",
            Some("host-check"),
        )
        .await;
        return fail(StatusCode::MISDIRECTED_REQUEST, "Unknown Host").into_response();
    }
    next.run(req).await
}

/// The signed-in person's cookie, for pages outside `/api` (setup).
async fn signed_in(State(b): State<Broker>, req: Request, next: Next) -> Response {
    if b.user(req.headers()).is_none() {
        b.record(
            "unknown",
            "setup.refused",
            req.uri().path(),
            "kept",
            Some("person.signed-in"),
        )
        .await;
        return fail(StatusCode::UNAUTHORIZED, "Sign in first").into_response();
    }
    next.run(req).await
}

/// An API error: a status and a JSON [`ApiError`].
pub struct Fail(StatusCode, String);

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, Json(ApiError { error: self.1 })).into_response()
    }
}

fn fail(status: StatusCode, msg: impl Into<String>) -> Fail {
    Fail(status, msg.into())
}

type Res<T> = Result<Json<T>, Fail>;

async fn csrf(req: Request, next: Next) -> Response {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    let marked = req.headers().get("x-muster").is_some_and(|v| v == "1");
    if req.uri().path().starts_with("/api/") && !safe && !marked {
        return fail(StatusCode::FORBIDDEN, "Missing header x-muster: 1").into_response();
    }
    next.run(req).await
}

fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v.to_string())
}

impl Broker {
    fn caller(&self, headers: &HeaderMap) -> Option<Caller> {
        let bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        if let Some(token) = bearer {
            return constant_eq(token, &self.0.communicator_token).then_some(Caller::Communicator);
        }
        let c = cookie(headers)?;
        self.state()
            .users
            .contains_key(&c)
            .then_some(Caller::Person)
    }

    fn user(&self, headers: &HeaderMap) -> Option<String> {
        let c = cookie(headers)?;
        self.state().users.get(&c).cloned()
    }

    /// Origin is our own page (WebSocket upgrades).
    pub(crate) fn own_origin(&self, headers: &HeaderMap) -> bool {
        let port = self.port();
        headers
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|o| {
                o == format!("http://127.0.0.1:{port}") || o == format!("http://localhost:{port}")
            })
    }

    /// Check the policy for this caller; a denial is audited with its rule.
    async fn allow(&self, caller: Caller, action: Action, target: &str) -> Result<(), Fail> {
        let d = policy::api(caller, action);
        if d.allow {
            return Ok(());
        }
        self.record(actor(caller), "api.denied", target, "kept", Some(d.rule))
            .await;
        Err(fail(StatusCode::FORBIDDEN, "Not allowed for this caller"))
    }
}

fn actor(caller: Caller) -> &'static str {
    match caller {
        Caller::Person => "You",
        Caller::Communicator => "communicator",
    }
}

fn constant_eq(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

async fn authenticate(State(b): State<Broker>, mut req: Request, next: Next) -> Response {
    match b.caller(req.headers()) {
        // The bearer token is for the communicator's tools only (T-04).
        Some(Caller::Communicator) if !req.uri().path().starts_with("/api/c/") => {
            b.record(
                "communicator",
                "api.denied",
                req.uri().path(),
                "kept",
                Some(policy::TOOLS_ONLY),
            )
            .await;
            fail(StatusCode::FORBIDDEN, "Not allowed for this caller").into_response()
        }
        Some(caller) => {
            req.extensions_mut().insert(caller);
            next.run(req).await
        }
        None => fail(StatusCode::UNAUTHORIZED, "Sign in first").into_response(),
    }
}

async fn git_unavailable() -> Fail {
    fail(
        StatusCode::SERVICE_UNAVAILABLE,
        "The Git proxy is not running",
    )
}

async fn me(State(b): State<Broker>, headers: HeaderMap) -> Json<Me> {
    let user = b.user(&headers);
    Json(Me {
        signed_in: user.is_some(),
        user,
        repository: b.0.forge.repository(),
        forge: b.0.forge.kind(),
    })
}

async fn auth_start(State(b): State<Broker>) -> Redirect {
    let callback = format!("http://127.0.0.1:{}/api/auth/github/callback", b.port());
    let state = random_hex(16);
    b.state().sign_in_states.add(state.clone());
    Redirect::to(&b.0.forge.sign_in_url(&callback, &state))
}

#[derive(Deserialize)]
struct Callback {
    code: Option<String>,
    state: Option<String>,
    installation_id: Option<String>,
}

async fn auth_callback(State(b): State<Broker>, Query(q): Query<Callback>) -> Response {
    // The callback must bring back a `state` this broker handed out (CSRF on sign-in).
    let known = q
        .state
        .as_deref()
        .is_some_and(|s| b.state().sign_in_states.take(s));
    if !known {
        b.record(
            "unknown",
            "auth.refused",
            "sign-in",
            "kept",
            Some("auth.state"),
        )
        .await;
        return fail(
            StatusCode::BAD_REQUEST,
            "This sign-in was not started here. Start again from the website.",
        )
        .into_response();
    }
    let cb = SignIn {
        code: q.code.as_deref(),
        installation_id: q.installation_id.as_deref(),
    };
    let user = match b.0.forge.sign_in(cb).await {
        Ok(u) => u,
        Err(e) => return fail(StatusCode::UNAUTHORIZED, e.to_string()).into_response(),
    };
    let token = random_hex(32);
    b.state().users.insert(token.clone(), user.clone());
    b.record(&user, "auth.sign_in", &user, "kept", None).await;
    let cookie = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax");
    let mut res = Redirect::to("/").into_response();
    if let Ok(v) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(header::SET_COOKIE, v);
    }
    res
}

/// For the macOS app's menu bar: the broker answers, and how many workers are connected.
/// No sign-in: it carries counts only, never names or ids.
async fn health(State(b): State<Broker>) -> Json<serde_json::Value> {
    let workers = b.state().conns.len();
    Json(serde_json::json!({ "ok": true, "workers": workers }))
}

async fn snapshot(State(b): State<Broker>) -> Json<Snapshot> {
    let repo = b.0.forge.repository();
    Json(b.state().snapshot(repo))
}

async fn live(State(b): State<Broker>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = b.0.live.subscribe();
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        // Missed events (lagged) or shutdown: end the stream so the UI reloads the snapshot.
        let ev = rx.recv().await.ok()?;
        let data = serde_json::to_string(&ev).unwrap_or_default();
        Some((Ok(Event::default().data(data)), rx))
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(std::time::Duration::from_secs(15)))
}

/// POST `/api/say`: `@name text` goes to that worker or session; anything else to the
/// communicator. Returns the person's line.
async fn say(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Json(body): Json<Say>,
) -> Res<Message> {
    b.allow(caller, Action::Say, "say").await?;
    let text = body.text.trim();
    if text.is_empty() {
        return Err(fail(StatusCode::BAD_REQUEST, "Nothing to send"));
    }
    if text.len() > MAX_SCREEN_CHUNK {
        return Err(fail(
            StatusCode::PAYLOAD_TOO_LARGE,
            "The message is too long",
        ));
    }
    let from = actor(caller);
    let (target, display, rest) = match text.strip_prefix('@') {
        Some(addressed) => {
            let (name, rest) = addressed
                .split_once(char::is_whitespace)
                .unwrap_or((addressed, ""));
            let Some((target, display)) = b.state().resolve(name) else {
                return Err(fail(
                    StatusCode::NOT_FOUND,
                    format!("No worker or session named {name}"),
                ));
            };
            (target, display, rest.trim())
        }
        None => (Target::Communicator, "communicator".to_string(), text),
    };
    if target != Target::Communicator {
        b.record(from, "message.send", &display, "passes through", None)
            .await;
    }
    Ok(Json(b.deliver(from, target, &display, rest).await))
}

async fn pairing_confirm(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Worker> {
    b.allow(caller, Action::ConfirmPairing, &id).await?;
    b.confirm_pairing(&id)
        .await
        .map(Json)
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such pairing"))
}

async fn pairing_reject(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<serde_json::Value> {
    b.allow(caller, Action::ConfirmPairing, &id).await?;
    if b.reject_pairing(&id).await {
        Ok(Json(serde_json::json!({})))
    } else {
        Err(fail(StatusCode::NOT_FOUND, "No such pairing"))
    }
}

impl Broker {
    /// Store a plan the communicator proposed, after checking it: workers exist and the tasks'
    /// owned paths do not overlap (docs/engineering/contract.md, Communicator).
    pub async fn propose_plan(
        &self,
        summary: &str,
        mut tasks: Vec<PlanTask>,
    ) -> Result<Plan, String> {
        if tasks.is_empty() {
            return Err("A plan needs at least one task".into());
        }
        for t in &mut tasks {
            t.owned_paths = t
                .owned_paths
                .iter()
                .map(|p| normalize_path(p).map_err(|e| format!("{}: {e}", t.title)))
                .collect::<Result<_, _>>()?;
        }
        {
            let st = self.state();
            let none = TaskId(String::new());
            let running = st.running_paths(&none);
            for t in &tasks {
                if !st.workers.contains_key(&t.worker) {
                    return Err(format!("No worker {}", t.worker));
                }
                if t.owned_paths.is_empty() {
                    return Err(format!("{} owns no paths", t.title));
                }
                for p in &t.owned_paths {
                    if let Some(q) = running.iter().find(|q| overlaps(p, q)) {
                        return Err(format!(
                            "{} owns {p}, which a running task owns ({q})",
                            t.title
                        ));
                    }
                }
            }
        }
        for (i, a) in tasks.iter().enumerate() {
            for b in &tasks[i + 1..] {
                for p in &a.owned_paths {
                    if let Some(q) = b.owned_paths.iter().find(|q| overlaps(p, q)) {
                        return Err(format!("{} and {} both own {p} / {q}", a.title, b.title));
                    }
                }
            }
        }
        let plan = Plan {
            id: PlanId(new_id("plan")),
            summary: summary.into(),
            tasks,
            state: PlanState::Proposed,
            created_ms: now_ms(),
        };
        self.state().plans.insert(plan.id.clone(), plan.clone());
        self.save(db::PLAN, &plan.id.0, &plan).await;
        self.record("communicator", "plan.propose", &plan.id.0, "kept", None)
            .await;
        self.live(Live::Plan(plan.clone()));
        Ok(plan)
    }
}

async fn plan_approve(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Plan> {
    decide_plan(b, caller, id, true).await
}

async fn plan_reject(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Plan> {
    decide_plan(b, caller, id, false).await
}

async fn decide_plan(b: Broker, caller: Caller, id: String, approve: bool) -> Res<Plan> {
    b.allow(caller, Action::DecidePlan, &id).await?;
    let plan = {
        let mut st = b.state();
        let plan = st
            .plans
            .get_mut(&PlanId(id.clone()))
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such plan"))?;
        if plan.state != PlanState::Proposed {
            return Err(fail(StatusCode::CONFLICT, "The plan was already decided"));
        }
        plan.state = if approve {
            PlanState::Approved
        } else {
            PlanState::Rejected
        };
        plan.clone()
    };
    b.save(db::PLAN, &id, &plan).await;
    b.record(
        "You",
        if approve {
            "plan.approve"
        } else {
            "plan.reject"
        },
        &id,
        "kept",
        None,
    )
    .await;
    b.live(Live::Plan(plan.clone()));
    if approve {
        for pt in &plan.tasks {
            b.add_task(Task {
                id: TaskId(String::new()),
                title: pt.title.clone(),
                goal: pt.goal.clone(),
                kind: TaskKind::Planned,
                status: TaskStatus::Queued,
                worker: Some(pt.worker.clone()),
                agent: Agent::Claude,
                branch: String::new(),
                owned_paths: pt.owned_paths.clone(),
                pull_request: None,
                reason: Some(pt.reason.clone()),
                plan: Some(plan.id.clone()),
            })
            .await;
        }
        b.start_queued().await;
    }
    Ok(Json(plan))
}

async fn approval_decide(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(body): Json<Decide>,
) -> Res<Approval> {
    b.allow(caller, Action::DecideApproval, &id).await?;
    let ended = {
        let st = b.state();
        st.approvals
            .get(&ApprovalId(id.clone()))
            .and_then(|a| a.task.as_ref())
            .and_then(|t| st.tasks.get(t))
            .is_some_and(|t| crate::git::ended(t.status))
    };
    if ended {
        b.record(
            actor(caller),
            "approval.refused",
            &id,
            "kept",
            Some("task.ended"),
        )
        .await;
        return Err(fail(StatusCode::CONFLICT, "The task has ended"));
    }
    let decided = {
        let mut st = b.state();
        match st.approvals.get_mut(&ApprovalId(id.clone())) {
            None => None,
            Some(a) if a.state != ApprovalState::Open => Some(None),
            Some(a) => {
                a.state = if body.allow {
                    ApprovalState::Approved
                } else {
                    ApprovalState::Denied
                };
                a.decided_in = Some("website".into());
                let a = a.clone();
                let tx = st.session_tx(&a.session);
                let s = crate::relay::set_session_state(&mut st, &a.session, SessionState::Working);
                let t = a
                    .task
                    .clone()
                    .and_then(|t| set_task_status(&mut st, &t, TaskStatus::Working));
                Some(Some((a, tx, s, t)))
            }
        }
    };
    let (a, tx, s, t) = match decided {
        None => return Err(fail(StatusCode::NOT_FOUND, "No such approval")),
        // The tab answered first: whichever answers first wins.
        Some(None) => {
            b.record(
                actor(caller),
                "approval.late_answer",
                &id,
                "kept",
                Some("approval.first-answer-wins"),
            )
            .await;
            return Err(fail(StatusCode::CONFLICT, "Already answered"));
        }
        Some(Some(x)) => x,
    };
    b.save(db::APPROVAL, &id, &a).await;
    b.record(
        "You",
        if body.allow {
            "approval.allow"
        } else {
            "approval.deny"
        },
        &id,
        "kept",
        None,
    )
    .await;
    b.live(Live::Approval(a.clone()));
    if let Some(s) = s {
        b.live(Live::Session(s));
    }
    if let Some(t) = t {
        b.save(db::TASK, &t.id.0, &t).await;
        b.live(Live::Task(t));
    }
    if let Some(tx) = tx {
        let _ = tx
            .send(BrokerMsg::Decide {
                session: a.session.clone(),
                approval: a.id.clone(),
                allow: body.allow,
            })
            .await;
    }
    Ok(Json(a))
}

async fn task_stop(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Task> {
    b.allow(caller, Action::StopTask, &id).await?;
    let tid = TaskId(id.clone());
    let task = {
        let mut st = b.state();
        let task = set_task_status(&mut st, &tid, TaskStatus::Stopped)
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"))?;
        st.paused_by_person.remove(&tid);
        task
    };
    end_sessions(&b, &tid).await;
    b.revoke_leases(crate::lease::Which::Task(&tid), "task.stop")
        .await;
    b.end_git(&tid).await;
    b.save(db::TASK, &id, &task).await;
    b.record(actor(caller), "task.stop", &id, "kept", None)
        .await;
    b.live(Live::Task(task.clone()));
    b.start_queued().await;
    Ok(Json(task))
}

/// End the task's live sessions: each ends and is unbound here, so its worker's later frames
/// (SessionStarted, Pushed, approvals) are refused and audited; the worker stops the agent.
async fn end_sessions(b: &Broker, tid: &TaskId) {
    let stops = {
        let mut st = b.state();
        let sessions: Vec<SessionId> = st
            .sessions
            .values()
            .filter(|s| s.info.task.as_ref() == Some(tid) && s.info.state != SessionState::Ended)
            .map(|s| s.info.id.clone())
            .collect();
        let mut stops = Vec::new();
        for s in sessions {
            let tx = st.session_tx(&s);
            let info = crate::relay::set_session_state(&mut st, &s, SessionState::Ended);
            if let Some(x) = st.sessions.get_mut(&s) {
                x.conn = None;
                x.info.controlled = false;
            }
            stops.push((s, tx, info));
        }
        stops
    };
    let mut workers = Vec::new();
    for (session, tx, info) in stops {
        if let Some(info) = info {
            workers.push(info.worker.clone());
            b.live(Live::Session(info));
        }
        if let Some(tx) = tx {
            let _ = tx.send(BrokerMsg::Stop { session }).await;
        }
    }
    for w in workers {
        let changed = b.state().refresh_worker(&w);
        if let Some(w) = changed {
            b.live(Live::Worker(w));
        }
    }
}

/// A failed or stopped task starts again as a new task: the same goal, plan, worker and owned
/// paths, a new id `<first attempt>-<n>` and so a new branch. The old task keeps its state.
async fn task_retry(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Task> {
    b.allow(caller, Action::RetryTask, &id).await?;
    let (old, new_id) = {
        let st = b.state();
        let old = st
            .tasks
            .get(&TaskId(id.clone()))
            .cloned()
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"))?;
        if !matches!(old.status, TaskStatus::Failed | TaskStatus::Stopped) {
            return Err(fail(
                StatusCode::CONFLICT,
                "Only a failed or stopped task can be retried",
            ));
        }
        if old.kind == TaskKind::OwnSession {
            return Err(fail(
                StatusCode::CONFLICT,
                "A session started in the worker's tab cannot be retried here",
            ));
        }
        let first = attempt_root(&old.id.0);
        let new_id = (2..)
            .map(|n| TaskId(format!("{first}-{n}")))
            .find(|t| !st.tasks.contains_key(t))
            .ok_or_else(|| fail(StatusCode::CONFLICT, "No attempt number left"))?;
        (old, new_id)
    };
    let task = b
        .add_task(Task {
            id: new_id,
            status: TaskStatus::Queued,
            branch: String::new(),
            pull_request: None,
            ..old.clone()
        })
        .await;
    b.record_detail(
        actor(caller),
        "task.retry",
        &old.id.0,
        format!("new={}", task.id.0),
    )
    .await;
    b.start_queued().await;
    Ok(Json(task))
}

async fn task_pause(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Task> {
    pause_or_resume(b, caller, id, true).await
}

async fn task_resume(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Task> {
    pause_or_resume(b, caller, id, false).await
}

/// Pause: the worker SIGSTOPs each live session's agent group, and the task shows Paused until
/// the person resumes it (a reconnect does not resume it). Resume: SIGCONT, back to Working, or
/// Needs you when an approval is still open.
async fn pause_or_resume(b: Broker, caller: Caller, id: String, pause: bool) -> Res<Task> {
    b.allow(caller, Action::PauseTask, &id).await?;
    let tid = TaskId(id.clone());
    let (task, sends) = {
        let mut st = b.state();
        let status = st
            .tasks
            .get(&tid)
            .map(|t| t.status)
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"))?;
        let ok = if pause {
            matches!(status, TaskStatus::Working | TaskStatus::NeedsYou)
        } else {
            status == TaskStatus::Paused && st.paused_by_person.contains(&tid)
        };
        if !ok {
            let why = if pause {
                "Only a working task can be paused"
            } else {
                "Only a task you paused can be resumed; a task paused by sleep resumes when its worker wakes"
            };
            return Err(fail(StatusCode::CONFLICT, why));
        }
        let sends: Vec<_> = st
            .sessions
            .values()
            .filter(|s| s.info.task.as_ref() == Some(&tid))
            .filter_map(|s| st.session_tx(&s.info.id).map(|tx| (s.info.id.clone(), tx)))
            .collect();
        if sends.is_empty() {
            return Err(fail(
                StatusCode::CONFLICT,
                "The task's worker is not connected",
            ));
        }
        let next = if pause {
            st.paused_by_person.insert(tid.clone());
            TaskStatus::Paused
        } else {
            st.paused_by_person.remove(&tid);
            let open = st
                .approvals
                .values()
                .any(|a| a.task.as_ref() == Some(&tid) && a.state == ApprovalState::Open);
            if open {
                TaskStatus::NeedsYou
            } else {
                TaskStatus::Working
            }
        };
        let task = set_task_status(&mut st, &tid, next)
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"))?;
        (task, sends)
    };
    for (session, tx) in sends {
        let msg = if pause {
            BrokerMsg::Pause { session }
        } else {
            BrokerMsg::Resume { session }
        };
        let _ = tx.send(msg).await;
    }
    b.save(db::TASK, &id, &task).await;
    let action = if pause { "task.pause" } else { "task.resume" };
    b.record(actor(caller), action, &id, "kept", None).await;
    b.live(Live::Task(task.clone()));
    Ok(Json(task))
}

/// `t-ab12cd-3` → `t-ab12cd`: the first attempt's id.
fn attempt_root(id: &str) -> &str {
    match id.rsplit_once('-') {
        Some((root, n)) if root.contains('-') && n.parse::<u32>().is_ok() => root,
        _ => id,
    }
}

async fn task_merge(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Res<Task> {
    b.allow(caller, Action::MergeTask, &id).await?;
    let tid = TaskId(id.clone());
    let pr = {
        let st = b.state();
        let t = st
            .tasks
            .get(&tid)
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"))?;
        t.pull_request
            .clone()
            .filter(|p| !p.merged)
            .ok_or_else(|| fail(StatusCode::CONFLICT, "No open pull request"))?
    };
    let merged = b.0.forge.merge(&pr).await.map_err(|e| match e {
        crate::forge::ForgeError::Conflict(m) => fail(StatusCode::CONFLICT, m),
        e => fail(StatusCode::BAD_GATEWAY, e.to_string()),
    })?;
    if merged == Merged::OnForge {
        // GitHub: the person merges on github.com; the task stays Ready.
        b.record("You", "task.merge.on_forge", &id, "kept", None)
            .await;
        let task = b.state().tasks.get(&tid).cloned();
        return task
            .map(Json)
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"));
    }
    let task = {
        let mut st = b.state();
        let t = st
            .tasks
            .get_mut(&tid)
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such task"))?;
        if let Some(p) = t.pull_request.as_mut() {
            p.merged = true;
        }
        t.status = TaskStatus::Merged;
        t.clone()
    };
    // Merged is done: its sessions end, so nothing shows Working for it.
    end_sessions(&b, &tid).await;
    b.revoke_leases(crate::lease::Which::Task(&tid), "task.merge")
        .await;
    b.end_git(&tid).await;
    b.save(db::TASK, &id, &task).await;
    b.record("You", "task.merge", &id, "kept", None).await;
    b.note_task(&task);
    b.live(Live::Task(task.clone()));
    Ok(Json(task))
}

async fn worker_settings(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(body): Json<WorkerSettings>,
) -> Res<Worker> {
    b.allow(caller, Action::WorkerSettings, &id).await?;
    let rec = {
        let mut st = b.state();
        let rec = st
            .workers
            .get_mut(&WorkerId(id.clone()))
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such worker"))?;
        rec.worker.role = body.role;
        rec.worker.context = body.context;
        rec.worker.agent_login = body.agent_login;
        rec.clone()
    };
    b.save(db::WORKER, &id, &rec).await;
    b.record("You", "worker.settings", &id, "kept", None).await;
    b.live(Live::Worker(rec.worker.clone()));
    Ok(Json(rec.worker))
}

async fn vault_get(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
) -> Res<VaultStatus> {
    b.allow(caller, Action::Vault, "vault").await?;
    Ok(Json(b.0.vault.status(now_ms())))
}

/// Store the token from `claude setup-token`. The token is never logged, audited or returned.
async fn vault_put(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Json(body): Json<VaultPut>,
) -> Res<VaultStatus> {
    b.allow(caller, Action::Vault, "vault").await?;
    let status =
        b.0.vault
            .put(&body.token, body.expires_ms, now_ms())
            .await
            .map_err(|e| match e {
                crate::vault::VaultError::BadToken(m) => fail(StatusCode::BAD_REQUEST, m),
                e => {
                    tracing::error!(error = %e, "storing the vault login");
                    fail(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "Could not store the login",
                    )
                }
            })?;
    let days = status.days_left.unwrap_or_default();
    b.record_detail("You", "vault.store", "claude", format!("days_left={days}"))
        .await;
    b.live(Live::Vault(status.clone()));
    Ok(Json(status))
}

async fn session_steps(State(b): State<Broker>, Path(id): Path<String>) -> Res<Vec<Step>> {
    let st = b.state();
    let s = st
        .sessions
        .get(&SessionId(id))
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such session"))?;
    Ok(Json(s.steps.iter().cloned().collect()))
}

async fn session_control(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(body): Json<Control>,
) -> Res<Session> {
    b.allow(caller, Action::Control, &id).await?;
    let s = {
        let mut st = b.state();
        let s = st
            .sessions
            .get_mut(&SessionId(id.clone()))
            .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such session"))?;
        if body.take && s.info.state == SessionState::Ended {
            return Err(fail(StatusCode::CONFLICT, "The session has ended"));
        }
        s.info.controlled = body.take;
        s.info.clone()
    };
    let action = if body.take {
        "session.control.take"
    } else {
        "session.control.release"
    };
    b.record("You", action, &id, "kept", None).await;
    b.live(Live::Session(s.clone()));
    Ok(Json(s))
}

/// GET `/forge/pulls/{n}`: the fake forge's pull request page (plain text).
async fn pull_page(State(b): State<Broker>, Path(n): Path<u64>) -> Response {
    let st = b.state();
    let Some(t) = st
        .tasks
        .values()
        .find(|t| t.pull_request.as_ref().is_some_and(|p| p.number == n))
    else {
        return (StatusCode::NOT_FOUND, "No such pull request\n").into_response();
    };
    let merged = t.pull_request.as_ref().is_some_and(|p| p.merged);
    let text = format!(
        "Pull request #{n}: {}\n\n{} into main ({})\nTask {}: {}\n\nMerge it from the task on the website.\n",
        t.title,
        t.branch,
        if merged { "merged" } else { "open" },
        t.id,
        t.goal
    );
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response()
}

#[derive(Deserialize)]
struct AuditQuery {
    after: Option<u64>,
    /// Only what concerns this task (its Details tab).
    task: Option<String>,
}

async fn audit(State(b): State<Broker>, Query(q): Query<AuditQuery>) -> Json<Vec<AuditEvent>> {
    let Some(task) = q.task else {
        return Json(b.0.audit.after(q.after.unwrap_or(0), 500));
    };
    // The task, its sessions, its approvals and its branch, as targets; the task in an actor
    // (`worker/task`) or a detail (`task=`, `new=`).
    let tid = TaskId(task.clone());
    let mut ids: std::collections::HashSet<String> =
        [task.clone(), format!("refs/heads/{}", tid.branch())].into();
    {
        let st = b.state();
        ids.extend(
            st.sessions
                .values()
                .filter(|s| s.info.task.as_ref() == Some(&tid))
                .map(|s| s.info.id.0.clone()),
        );
        ids.extend(
            st.approvals
                .values()
                .filter(|a| a.task.as_ref() == Some(&tid))
                .map(|a| a.id.0.clone()),
        );
    }
    let in_actor = format!("/{task}");
    let in_detail = [format!("task={task}"), format!("new={task}")];
    Json(b.0.audit.matching(
        |e| {
            ids.contains(&e.target)
                || e.actor.ends_with(&in_actor)
                || e.detail.as_deref().is_some_and(|d| {
                    d.split_whitespace()
                        .any(|w| in_detail.iter().any(|x| x == w))
                })
        },
        500,
    ))
}

/// One task of a plan as the communicator writes it: the worker by name or id.
#[derive(Deserialize)]
struct CPlanTask {
    title: String,
    goal: String,
    worker: String,
    reason: String,
    owned_paths: Vec<String>,
}

#[derive(Deserialize)]
struct CPlan {
    summary: String,
    tasks: Vec<CPlanTask>,
}

#[derive(Deserialize)]
struct CSend {
    to: String,
    text: String,
}

/// The communicator's tools (`muster mcp --communicator`): bearer token only, every call audited.
async fn c_allow(b: &Broker, caller: Caller, tool: &str) -> Result<(), Fail> {
    b.allow(caller, Action::CommunicatorTool, tool).await?;
    b.record(
        "communicator",
        &format!("communicator.{tool}"),
        tool,
        "kept",
        Some(policy::api(caller, Action::CommunicatorTool).rule),
    )
    .await;
    Ok(())
}

/// GET `/api/c/workers`: name, state, role, folder and running sessions of each paired worker.
async fn c_workers(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
) -> Res<serde_json::Value> {
    c_allow(&b, caller, "list_workers").await?;
    let st = b.state();
    let workers: Vec<_> = st
        .workers
        .values()
        .map(|w| {
            let sessions: Vec<_> = st
                .sessions
                .values()
                .filter(|s| s.info.worker == w.worker.id && s.info.state != SessionState::Ended)
                .map(|s| serde_json::json!({"id": s.info.id, "task": s.info.task, "state": s.info.state}))
                .collect();
            serde_json::json!({
                "id": w.worker.id,
                "name": w.worker.name,
                "state": w.worker.state,
                "role": w.worker.role,
                "folder": w.worker.folder,
                "sessions": sessions,
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(workers)))
}

/// GET `/api/c/tasks`: id, title, status, worker, branch and pull request of each task.
async fn c_tasks(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
) -> Res<serde_json::Value> {
    c_allow(&b, caller, "list_tasks").await?;
    let st = b.state();
    let tasks: Vec<_> = st
        .tasks
        .values()
        .map(|t| {
            let worker = t.worker.as_ref().map(|w| {
                st.workers
                    .get(w)
                    .map_or(w.0.clone(), |r| r.worker.name.clone())
            });
            serde_json::json!({
                "id": t.id,
                "title": t.title,
                "status": t.status,
                "worker": worker,
                "branch": t.branch,
                "owned_paths": t.owned_paths,
                "pull_request": t.pull_request.as_ref().map(|p| &p.url),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(tasks)))
}

/// POST `/api/c/plans`: check and store a plan; 400 with the reason when it is not valid.
async fn c_plan(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Json(body): Json<CPlan>,
) -> Res<Plan> {
    c_allow(&b, caller, "propose_plan").await?;
    let tasks = {
        let st = b.state();
        let mut tasks = Vec::with_capacity(body.tasks.len());
        for t in body.tasks {
            let Some((Target::Worker(worker), _)) = st.resolve(&t.worker) else {
                let known: Vec<_> = st
                    .workers
                    .values()
                    .map(|w| w.worker.name.as_str())
                    .collect();
                return Err(fail(
                    StatusCode::BAD_REQUEST,
                    format!(
                        "No paired worker named {}. Paired workers: {}",
                        t.worker,
                        if known.is_empty() {
                            "none".into()
                        } else {
                            known.join(", ")
                        }
                    ),
                ));
            };
            if t.reason.trim().is_empty() {
                return Err(fail(
                    StatusCode::BAD_REQUEST,
                    format!("{}: say why you chose {}", t.title, t.worker),
                ));
            }
            tasks.push(PlanTask {
                title: t.title,
                goal: t.goal,
                worker,
                reason: t.reason,
                owned_paths: t.owned_paths,
            });
        }
        tasks
    };
    match b.propose_plan(&body.summary, tasks).await {
        Ok(plan) => Ok(Json(plan)),
        Err(e) => {
            b.record("communicator", "plan.refused", "plan", "kept", None)
                .await;
            Err(fail(StatusCode::BAD_REQUEST, e))
        }
    }
}

/// POST `/api/c/send`: relay a message to a worker, a session or a task. The sender is always
/// "communicator", set here from the token.
async fn c_send(
    State(b): State<Broker>,
    Extension(caller): Extension<Caller>,
    Json(body): Json<CSend>,
) -> Res<Message> {
    c_allow(&b, caller, "send").await?;
    let text = body.text.trim();
    if text.is_empty() {
        return Err(fail(StatusCode::BAD_REQUEST, "Nothing to send"));
    }
    if text.len() > MAX_SCREEN_CHUNK {
        return Err(fail(
            StatusCode::PAYLOAD_TOO_LARGE,
            "The message is too long",
        ));
    }
    let resolved = b.state().resolve(&body.to);
    let (target, display) = match resolved {
        Some((Target::Communicator, _)) => {
            return Err(fail(StatusCode::BAD_REQUEST, "You are the communicator"));
        }
        Some(x) => x,
        None => {
            return Err(fail(
                StatusCode::NOT_FOUND,
                format!("No worker, session or task named {}", body.to),
            ));
        }
    };
    b.record(
        "communicator",
        "message.send",
        &display,
        "passes through",
        None,
    )
    .await;
    Ok(Json(
        b.deliver("communicator", target, &display, text).await,
    ))
}
