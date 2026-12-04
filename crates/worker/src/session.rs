//! One agent session: a worktree, `claude` in a pty we own, its hook socket, approvals, finish.
//!
//! Each session is one actor task. Blocking pty I/O runs on plain threads (reader, writer, waiter)
//! that talk to the actor over channels.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use muster_proto::api::{Step, StepKind};
use muster_proto::worker::{Outcome, WorkerMsg};
use muster_proto::{ApprovalId, MAX_SCREEN_CHUNK, SessionId, TaskId};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tokio::sync::{mpsc, oneshot};

use crate::conn::LiveSessions;
use crate::error::{Error, Result};
use crate::events::{self, event_name};
use crate::tab::{Screen, Tab};
use crate::{git, os};

/// Environment the agent may see (CLAUDE.md: an allowlist; never CLAUDE_CODE_* or tokens).
pub const ENV_ALLOW: &[&str] = &["PATH", "HOME", "USER", "LOGNAME", "LANG", "SHELL", "TMPDIR"];

/// Never passed to the agent, even if someone adds them to [`ENV_ALLOW`]: GitHub tokens.
pub const ENV_NEVER: &[&str] = &[
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
];

/// Bash commands the agent may run without asking: these exact command lines, no options added
/// (a prefix rule would let `git diff --no-index`, `git log --output=` or `git commit -F` read and
/// write outside the worktree). Everything else asks on the website or in the tab.
const ALLOW_BASH: &[&str] = &[
    "git status",
    "git diff",
    "git diff --stat",
    "git log --oneline -20",
];

/// Bash commands the agent may never run: Muster pushes and talks to GitHub, not the agent.
const DENY_BASH: &[&str] = &["gh", "git push", "git remote", "git config"];

/// Git options that read or write outside the worktree or run a program, in any git command.
/// A `*` in a Bash rule matches any text, spaces included, and may stand at the start, in the
/// middle or at the end; `Bash(git * main)` matches `git -c core.fsmonitor=<script> diff main`
/// (code.claude.com/docs/en/permissions, "Wildcard patterns").
const DENY_GIT_OPTIONS: &[&str] = &[
    "Bash(git * --no-index*)",
    "Bash(git * --output*)",
    "Bash(git -c *)",
    "Bash(git * -c *)",
    "Bash(git * --exec-path*)",
    "Bash(git * --upload-pack*)",
    "Bash(git * --template*)",
];

/// Home folders the agent may never read or edit (credentials, other tools' config, Muster).
const DENY_HOME: &[&str] = &[
    "~/.ssh/**",
    "~/.aws/**",
    "~/.config/**",
    "~/Library/Keychains/**",
    "~/.muster/**",
];

/// Said first in every task session's prompt, before the worker context and the goal.
pub fn preamble(branch: &str) -> String {
    format!(
        "You work on branch {branch} in this worktree. Commit your work with git; when you \
stop, Muster pushes the branch and opens the pull request. There is no git remote and no GitHub \
access here, so do not push, add remotes, use gh or open pull requests yourself. Do not install \
packages unless the task says so. Other tasks' branches are at origin/muster/<task>, refreshed \
when a message arrives. To find other workers use the muster list_workers tool; to talk to them \
or the communicator, use the muster send tool."
    )
}
/// Hook events the worker listens to (SP-2 driver contract).
const HOOK_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "SessionEnd",
];

/// Set to the session id in the agent's environment; Stop kills every process that still carries
/// it, including ones that left the process tree.
const SESSION_ENV: &str = "MUSTER_SESSION";

/// `list_workers` calls one session may have waiting for the broker.
const MAX_LISTING: usize = 4;

const NOT_VISIBLE: &str = "This session is not known to the broker yet; change a file first.";

/// Wait after SIGTERM before SIGKILL (stop rule).
const STOP_GRACE: Duration = Duration::from_secs(3);

/// What every session shares.
pub struct Ctx {
    pub muster_dir: PathBuf,
    pub outbox: mpsc::UnboundedSender<WorkerMsg>,
    pub tab: Arc<Tab>,
    pub hook_exe: PathBuf,
    pub agent_cmd: Vec<String>,
    pub git_lock: tokio::sync::Mutex<()>,
    pub ended: mpsc::UnboundedSender<SessionId>,
    pub live: LiveSessions,
    /// Sessions for `muster attach`.
    pub attach: Arc<crate::attach::Hub>,
}

impl Ctx {
    fn worktrees(&self) -> PathBuf {
        self.muster_dir.join("worktrees")
    }
    fn repo(&self) -> PathBuf {
        self.muster_dir.join("repo")
    }
}

/// Commands from the broker or the tab.
#[derive(Debug)]
pub enum Cmd {
    Input(Vec<u8>),
    Deliver(String),
    Decide {
        approval: ApprovalId,
        allow: bool,
    },
    Snapshot,
    Resize {
        cols: u16,
        rows: u16,
    },
    Stop,
    /// true: SIGSTOP the agent's group; false: SIGCONT.
    Pause(bool),
    OwnTask(TaskId),
    OwnGit(String),
    /// The broker's answer to the `list_workers` call with this id.
    Workers {
        id: u64,
        ok: bool,
        text: String,
    },
}

pub struct Spec {
    pub id: SessionId,
    pub task: Option<TaskId>,
    pub title: String,
    /// None: an own session the person types into (F-8).
    pub prompt: Option<String>,
    pub git_url: Option<String>,
    pub base: Option<String>,
    pub size: (u16, u16),
    /// Paths the task owns (empty for an own session until it changes files).
    pub owned_paths: Vec<String>,
    /// The login the broker lent, if any (ADR-026).
    pub login: crate::lease::Login,
}

/// The worker's handle on a session.
pub struct Handle {
    pub cmd: mpsc::UnboundedSender<Cmd>,
}

enum Ev {
    Cmd(Cmd),
    Hook(Value, oneshot::Sender<String>),
    /// A peer tool call from `muster mcp --session` on this session's socket.
    Peer(Value, oneshot::Sender<String>),
    Trust,
    Exited(bool),
}

enum PtyOp {
    Bytes(Vec<u8>),
    Pause(u64),
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn short_hex(n: usize) -> String {
    (0..n)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

pub fn new_session_id() -> SessionId {
    SessionId(format!("s-{}", short_hex(4)))
}

fn nz(x: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(x.max(1)).unwrap_or(std::num::NonZeroU16::MIN)
}

pub fn new_screen(cols: u16, rows: u16) -> Screen {
    Arc::new(Mutex::new(vt100::Parser::new(nz(rows), nz(cols), 1000)))
}

/// Single-quote for `sh -c`.
fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The `--settings` file: every hook runs `<exe> hook --sock <sock>`.
pub fn hook_settings(hook_exe: &Path, sock: &Path) -> Value {
    let cmd = format!(
        "{} hook --sock {}",
        shq(&hook_exe.to_string_lossy()),
        shq(&sock.to_string_lossy())
    );
    let mut hooks = serde_json::Map::new();
    for ev in HOOK_EVENTS {
        let mut h = json!({"type": "command", "command": cmd});
        if *ev == "PermissionRequest" {
            // Hold the dialog open while the person decides on the website (SP-2).
            h["timeout"] = json!(600);
        }
        let entry = if matches!(*ev, "PreToolUse" | "PermissionRequest" | "PostToolUse") {
            json!([{"matcher": "*", "hooks": [h]}])
        } else {
            json!([{"hooks": [h]}])
        };
        hooks.insert((*ev).into(), entry);
    }
    json!({ "hooks": hooks })
}

/// The settings file: our hooks, the permission rules, and no attribution on commits or pull
/// requests (`--setting-sources ""` drops the person's own attribution setting).
pub fn session_settings(hook_exe: &Path, sock: &Path, permissions: Value) -> Value {
    let mut v = hook_settings(hook_exe, sock);
    v["permissions"] = permissions;
    v["attribution"] = json!({"commit": "", "pr": ""});
    v
}

/// Permission rules for one session. `muster_dir` is this worker's `<folder>/.muster`.
///
/// The file tools refuse paths outside the working directory (the worktree), which also covers
/// other sessions' worktrees, including ones made later: `permissions.blockReadsOutsideWorkingDirectories`
/// and `permissions.blockWritesOutsideWorkingDirectories` (code.claude.com/docs/en/permissions,
/// "Block file-tool reads and writes outside the working directories"; writes need Claude Code
/// 2.1.314 or later). The deny rules stay for the secrets, should a file tool reach them anyway.
pub fn permissions(muster_dir: &Path) -> Value {
    // No `:*`: a rule without it matches that exact command only.
    let allow: Vec<String> = ALLOW_BASH.iter().map(|c| format!("Bash({c})")).collect();
    let mut deny: Vec<String> = DENY_BASH.iter().map(|c| format!("Bash({c}:*)")).collect();
    deny.extend(DENY_GIT_OPTIONS.iter().map(|r| r.to_string()));
    // `//` starts an absolute path in a rule.
    let abs = |p: &Path| format!("/{}", p.to_string_lossy());
    let mut paths: Vec<String> = DENY_HOME.iter().map(|p| p.to_string()).collect();
    paths.extend([
        abs(&muster_dir.join("worker.json")),
        abs(&muster_dir.join("worker.log")),
        abs(&muster_dir.join("repo")) + "/**",
        abs(&muster_dir.join("sessions")) + "/**",
    ]);
    for p in &paths {
        // Edit rules cover Write too.
        deny.push(format!("Read({p})"));
        deny.push(format!("Edit({p})"));
    }
    json!({
        "allow": allow,
        "deny": deny,
        "blockReadsOutsideWorkingDirectories": true,
        "blockWritesOutsideWorkingDirectories": true,
    })
}

/// The `--mcp-config` file: one server, `<exe> mcp --session --sock <sock>` (peer tools).
pub fn mcp_config(exe: &Path, sock: &Path) -> Value {
    json!({"mcpServers": {"muster": {
        "type": "stdio",
        "command": exe.to_string_lossy(),
        "args": ["mcp", "--session", "--sock", sock.to_string_lossy()],
        "env": {},
    }}})
}

/// Peer tools the agent may call without asking.
const PEER_TOOLS: &str = "mcp__muster__send,mcp__muster__whoami,mcp__muster__list_workers";

/// The agent's argv after the program: repository agent config off (T-02), our hooks and our
/// peer tools on.
pub fn agent_args(settings: &Path, mcp: &Path, prompt: Option<&str>) -> Vec<String> {
    // `--mcp-config` and `--allowedTools` take several values, so a single-value flag
    // (`--settings`) must come between them and the prompt.
    let mcp = mcp.to_string_lossy();
    let settings = settings.to_string_lossy();
    let mut a: Vec<String> = [
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        &mcp,
        "--allowedTools",
        PEER_TOOLS,
        "--permission-mode",
        "acceptEdits",
        "--settings",
        &settings,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(p) = prompt {
        // A prompt that starts with '-' would be read as a flag.
        a.push(if p.starts_with('-') {
            format!(" {p}")
        } else {
            p.to_string()
        });
    }
    a
}

/// Start a session: worktree, settings, socket, pty, actor. Commands sent on `rx` before the
/// agent is up wait in the channel.
pub async fn start(ctx: Arc<Ctx>, spec: Spec, rx: mpsc::UnboundedReceiver<Cmd>, screen: Screen) {
    let id = spec.id.clone();
    let own = spec.task.is_none();
    if !own && let Ok(mut l) = ctx.live.lock() {
        l.push(id.clone());
    }
    match prepare(&ctx, &spec, screen.clone()).await {
        Ok(parts) => {
            let actor = Actor::new(ctx.clone(), spec, parts, screen);
            actor.run(rx).await;
        }
        Err(e) => {
            tracing::warn!(session = %id, error = %e, "session failed to start");
            if own {
                ctx.tab.note(&format!("Could not start a session: {e}"));
            } else {
                let _ = ctx.outbox.send(WorkerMsg::Event {
                    session: id.clone(),
                    event: Step {
                        kind: StepKind::Notice,
                        text: events::truncate(&format!("Could not start: {e}"), events::MAX_TEXT),
                        tool: None,
                        at_ms: now_ms(),
                    },
                });
                let _ = ctx.outbox.send(WorkerMsg::SessionEnded {
                    session: id.clone(),
                    outcome: Outcome::Failed,
                });
            }
            end_bookkeeping(&ctx, &id);
        }
    }
}

fn end_bookkeeping(ctx: &Ctx, id: &SessionId) {
    if let Ok(mut l) = ctx.live.lock() {
        l.retain(|x| x != id);
    }
    ctx.tab.remove(id);
    let _ = ctx.ended.send(id.clone());
}

struct Parts {
    wt: PathBuf,
    branch: String,
    sock: PathBuf,
    pid: i32,
    master: Box<dyn MasterPty + Send>,
    pty: std::sync::mpsc::Sender<PtyOp>,
    events_tx: mpsc::UnboundedSender<Ev>,
    events_rx: mpsc::UnboundedReceiver<Ev>,
    visible: Arc<AtomicBool>,
    watch_trust: Arc<AtomicBool>,
    listener_task: tokio::task::JoinHandle<()>,
}

async fn prepare(ctx: &Arc<Ctx>, spec: &Spec, screen: Screen) -> Result<Parts> {
    let repo = ctx.repo();
    let (dir_name, branch, start_point) = {
        let _g = ctx.git_lock.lock().await;
        match (&spec.task, &spec.git_url) {
            (Some(task), Some(url)) => {
                let base = spec.base.clone().unwrap_or_else(|| "main".into());
                git::ensure_repo(&repo, url).await?;
                (task.0.clone(), task.branch(), format!("origin/{base}"))
            }
            _ => {
                if !repo.join(".git").exists() {
                    return Err(Error::Pty(
                        "no repository yet: this worker gets its clone with its first task".into(),
                    ));
                }
                let base = match &spec.base {
                    Some(b) => b.clone(),
                    None => git::default_base(&repo)
                        .await
                        .ok_or_else(|| Error::Pty("the clone has no branches".into()))?,
                };
                let tmp = spec.id.0.trim_start_matches("s-").to_string();
                (
                    format!("own-{tmp}"),
                    format!("muster/tmp-{tmp}"),
                    format!("origin/{base}"),
                )
            }
        }
    };
    if dir_name.is_empty() || dir_name.contains('/') || dir_name.starts_with('.') {
        return Err(Error::Pty(format!("bad task id {dir_name:?}")));
    }
    let wt = ctx.worktrees().join(&dir_name);
    {
        let _g = ctx.git_lock.lock().await;
        std::fs::create_dir_all(ctx.worktrees())?;
        git::add_worktree(&repo, &wt, &branch, &start_point).await?;
    }

    // Settings and hook socket.
    let short = short_hex(4);
    let sock = os::hook_socket_path(&short);
    let _ = std::fs::remove_file(&sock);
    let sess_dir = ctx.muster_dir.join("sessions").join(&spec.id.0);
    std::fs::create_dir_all(&sess_dir)?;
    // An empty gh config: `gh` in the session never sees the person's GitHub login.
    let gh_dir = sess_dir.join("gh");
    std::fs::create_dir_all(&gh_dir)?;
    // A lent login gets its own empty Claude config folder, so this computer's login is unused.
    let claude_dir = sess_dir.join("claude");
    if spec.login.lent() {
        crate::lease::prepare_config_dir(&claude_dir)?;
    }
    let settings = sess_dir.join("settings.json");
    write_private(
        &settings,
        &serde_json::to_vec_pretty(&session_settings(
            &ctx.hook_exe,
            &sock,
            permissions(&ctx.muster_dir),
        ))?,
    )?;
    let mcp = sess_dir.join("mcp.json");
    write_private(
        &mcp,
        &serde_json::to_vec_pretty(&mcp_config(&ctx.hook_exe, &sock))?,
    )?;
    let listener = UnixListener::bind(&sock)?;
    // Every hook and MCP request must carry this; the agent gets it in its environment.
    let token = short_hex(16);
    let (events_tx, events_rx) = mpsc::unbounded_channel();
    let listener_task = tokio::spawn(serve_hooks(
        listener,
        events_tx.clone(),
        token.clone(),
        spec.id.clone(),
    ));

    // The agent in a pty: cwd = worktree, empty environment plus the allowlist.
    let (cols, rows) = spec.size;
    let pair = native_pty_system()
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| Error::Pty(e.to_string()))?;
    let program = ctx
        .agent_cmd
        .first()
        .cloned()
        .unwrap_or_else(|| "claude".into());
    let mut cmd = CommandBuilder::new(&program);
    for a in ctx.agent_cmd.iter().skip(1) {
        cmd.arg(a);
    }
    let prompt = spec
        .prompt
        .as_deref()
        .map(|p| format!("{}\n\n{p}", preamble(&branch)));
    for a in agent_args(&settings, &mcp, prompt.as_deref()) {
        cmd.arg(a);
    }
    cmd.cwd(&wt);
    cmd.env_clear();
    for (k, v) in session_env(|k| std::env::var(k).ok(), &gh_dir) {
        cmd.env(k, v);
    }
    for (k, v) in spec.login.env(&claude_dir) {
        cmd.env(k, v);
    }
    cmd.env(crate::hook::TOKEN_ENV, &token);
    cmd.env(SESSION_ENV, &spec.id.0);
    let mut child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| Error::Pty(format!("cannot start {program}: {e}")))?;
    drop(pair.slave);
    let pid = child
        .process_id()
        .ok_or_else(|| Error::Pty("agent has no pid".into()))? as i32;
    tracing::info!(session = %spec.id, pid, wt = %wt.display(), "agent started");

    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| Error::Pty(e.to_string()))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| Error::Pty(e.to_string()))?;
    let visible = Arc::new(AtomicBool::new(spec.task.is_some()));
    let watch_trust = Arc::new(AtomicBool::new(true));

    // Reader: pty -> vt100 + broker + tab.
    {
        let (ctx, id, screen, visible, watch_trust, tx) = (
            ctx.clone(),
            spec.id.clone(),
            screen,
            visible.clone(),
            watch_trust.clone(),
            events_tx.clone(),
        );
        std::thread::spawn(move || {
            read_pty(reader, &ctx, &id, &screen, &visible, &watch_trust, &tx)
        });
    }
    // Writer: one thread, so a slow agent never blocks the actor.
    let (pty_tx, pty_rx) = std::sync::mpsc::channel::<PtyOp>();
    std::thread::spawn(move || write_pty(writer, pty_rx));
    // Waiter.
    {
        let tx = events_tx.clone();
        std::thread::spawn(move || {
            let ok = child.wait().map(|s| s.success()).unwrap_or(false);
            let _ = tx.send(Ev::Exited(ok));
        });
    }

    Ok(Parts {
        wt,
        branch,
        sock,
        pid,
        master: pair.master,
        pty: pty_tx,
        events_tx,
        events_rx,
        visible,
        watch_trust,
        listener_task,
    })
}

/// The agent's whole environment: the allowlist (never a GitHub token), TERM, and an empty
/// per-session `GH_CONFIG_DIR`.
pub fn session_env(get: impl Fn(&str) -> Option<String>, gh_dir: &Path) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = ENV_ALLOW
        .iter()
        .filter(|k| !ENV_NEVER.contains(k))
        .filter_map(|k| get(k).map(|v| (k.to_string(), v)))
        .collect();
    env.push(("TERM".into(), "xterm-256color".into()));
    env.push((
        "GH_CONFIG_DIR".into(),
        gh_dir.to_string_lossy().into_owned(),
    ));
    env
}

/// Write a file only its owner can read (mode 0600).
fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(data)?;
    Ok(())
}

fn read_pty(
    mut reader: Box<dyn Read + Send>,
    ctx: &Ctx,
    id: &SessionId,
    screen: &Screen,
    visible: &AtomicBool,
    watch_trust: &AtomicBool,
    tx: &mpsc::UnboundedSender<Ev>,
) {
    let mut buf = [0u8; MAX_SCREEN_CHUNK];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        let data = &buf[..n];
        let trust = {
            let Ok(mut p) = screen.lock() else { break };
            p.process(data);
            watch_trust.load(Ordering::Relaxed) && {
                let s = p.screen().contents().to_lowercase();
                s.contains("trust this folder") || s.contains("do you trust")
            }
        };
        if trust {
            watch_trust.store(false, Ordering::Relaxed);
            let _ = tx.send(Ev::Trust);
        }
        if visible.load(Ordering::Relaxed) {
            send_screen(&ctx.outbox, id, data);
        }
        ctx.tab.output(id, data);
        ctx.attach.output(id, data);
    }
}

#[derive(Debug, PartialEq)]
enum TrustDialog {
    Gone,
    NoSelected,
    YesSelected,
}

/// Where the folder-trust dialog is, read from the current screen.
fn trust_dialog_state(screen: &Screen) -> TrustDialog {
    let Ok(p) = screen.lock() else {
        return TrustDialog::Gone;
    };
    trust_dialog_from_text(&p.screen().contents())
}

fn trust_dialog_from_text(text: &str) -> TrustDialog {
    let lower = text.to_lowercase();
    if !lower.contains("trust this folder") {
        return TrustDialog::Gone;
    }
    let yes_selected = lower.lines().any(|l| {
        l.contains("yes, i trust this folder")
            && (l.contains('❯') || l.contains('›') || l.contains('>'))
    });
    if yes_selected {
        TrustDialog::YesSelected
    } else {
        TrustDialog::NoSelected
    }
}

/// Screen bytes as frames of at most `MAX_SCREEN_CHUNK` bytes.
fn send_screen(outbox: &mpsc::UnboundedSender<WorkerMsg>, id: &SessionId, data: &[u8]) {
    for chunk in data.chunks(MAX_SCREEN_CHUNK) {
        let _ = outbox.send(WorkerMsg::Screen {
            session: id.clone(),
            data: B64.encode(chunk),
        });
    }
}

fn write_pty(mut w: Box<dyn Write + Send>, rx: std::sync::mpsc::Receiver<PtyOp>) {
    while let Ok(op) = rx.recv() {
        match op {
            PtyOp::Bytes(b) => {
                if w.write_all(&b).and_then(|_| w.flush()).is_err() {
                    break;
                }
            }
            PtyOp::Pause(ms) => std::thread::sleep(Duration::from_millis(ms)),
        }
    }
}

/// Equal, without stopping at the first different byte.
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// One connection per hook run: read one JSON line, check its token (any other connection is
/// refused and logged), hand it to the actor, write its reply.
async fn serve_hooks(
    listener: UnixListener,
    tx: mpsc::UnboundedSender<Ev>,
    token: String,
    id: SessionId,
) {
    let token = Arc::new(token);
    while let Ok((stream, _)) = listener.accept().await {
        let (tx, token, id) = (tx.clone(), token.clone(), id.clone());
        tokio::spawn(async move {
            let (r, mut w) = stream.into_split();
            let mut line = String::new();
            let mut r = BufReader::new(r);
            if r.read_line(&mut line).await.is_err() {
                return;
            }
            let Ok(mut v) = serde_json::from_str::<Value>(&line) else {
                return;
            };
            let given = v
                .as_object_mut()
                .and_then(|o| o.remove(crate::hook::TOKEN_KEY));
            if !given
                .as_ref()
                .and_then(Value::as_str)
                .is_some_and(|t| same_token(t, &token))
            {
                tracing::warn!(session = %id, "refused a socket connection without the session token");
                return;
            }
            let (reply_tx, reply_rx) = oneshot::channel();
            let ev = if v.get(crate::mcp::PEER_KEY).is_some() {
                Ev::Peer(v, reply_tx)
            } else {
                Ev::Hook(v, reply_tx)
            };
            if tx.send(ev).is_err() {
                return;
            }
            let reply = reply_rx.await.unwrap_or_default();
            let _ = w.write_all(reply.as_bytes()).await;
            let _ = w.shutdown().await;
        });
    }
}

struct Pending {
    /// From the matched PreToolUse; a tab rejection is found by it in the transcript.
    tool_use_id: Option<String>,
    reply: oneshot::Sender<String>,
}

struct Actor {
    ctx: Arc<Ctx>,
    id: SessionId,
    task: Option<TaskId>,
    /// Started from the tab with no task (F-8).
    own: bool,
    title: String,
    git_url: Option<String>,
    parts: Parts,
    screen: Screen,
    pre: VecDeque<Value>,
    approvals: HashMap<ApprovalId, Pending>,
    transcript: Option<PathBuf>,
    /// Where the transcript is read from: its length when the first open approval opened.
    transcript_pos: u64,
    /// Delivers held while an approval is open (typed keys would answer the dialog).
    held: VecDeque<String>,
    /// `list_workers` calls waiting for the broker, by request id, with when they were asked.
    listing: HashMap<u64, (Instant, oneshot::Sender<String>)>,
    next_list_id: u64,
    last_pushed: Option<String>,
    stopping: bool,
    owned: BTreeSet<String>,
    first_prompt: Option<String>,
}

impl Actor {
    fn new(ctx: Arc<Ctx>, spec: Spec, parts: Parts, screen: Screen) -> Self {
        Self {
            ctx,
            id: spec.id,
            own: spec.task.is_none(),
            task: spec.task,
            title: spec.title,
            git_url: spec.git_url,
            parts,
            screen,
            pre: VecDeque::new(),
            approvals: HashMap::new(),
            transcript: None,
            transcript_pos: 0,
            held: VecDeque::new(),
            listing: HashMap::new(),
            next_list_id: 0,
            last_pushed: None,
            stopping: false,
            owned: spec.owned_paths.into_iter().collect(),
            first_prompt: None,
        }
    }

    fn visible(&self) -> bool {
        self.parts.visible.load(Ordering::Relaxed)
    }

    fn out(&self, msg: WorkerMsg) {
        if self.visible() {
            let _ = self.ctx.outbox.send(msg);
        }
    }

    fn step(&self, kind: StepKind, text: &str, tool: Option<String>) {
        self.out(WorkerMsg::Event {
            session: self.id.clone(),
            event: Step {
                kind,
                text: events::truncate(text, events::MAX_TEXT),
                tool,
                at_ms: now_ms(),
            },
        });
    }

    fn set_state(&self, state: &str) {
        self.ctx
            .tab
            .upsert(&self.id, &self.title, state, &self.screen);
    }

    fn type_bytes(&self, b: &[u8]) {
        let _ = self.parts.pty.send(PtyOp::Bytes(b.to_vec()));
    }

    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Cmd>) {
        if self.visible() {
            let _ = self.ctx.outbox.send(WorkerMsg::SessionStarted {
                session: self.id.clone(),
            });
        }
        self.set_state("working");
        let mut tick = tokio::time::interval(Duration::from_millis(300));
        let mut events_rx = {
            let (_tx, dummy) = mpsc::unbounded_channel();
            std::mem::replace(&mut self.parts.events_rx, dummy)
        };
        let outcome = loop {
            let ev = tokio::select! {
                c = rx.recv() => match c {
                    Some(c) => Ev::Cmd(c),
                    None => Ev::Cmd(Cmd::Stop),
                },
                e = events_rx.recv() => match e {
                    Some(e) => e,
                    None => Ev::Exited(false),
                },
                _ = tick.tick() => {
                    if !self.approvals.is_empty() {
                        self.tail_transcript();
                    }
                    continue;
                }
            };
            match ev {
                Ev::Cmd(c) => self.on_cmd(c).await,
                Ev::Hook(v, reply) => self.on_hook(v, reply).await,
                Ev::Peer(v, reply) => self.on_peer(&v, reply),
                Ev::Trust => self.on_trust().await,
                Ev::Exited(ok) => {
                    break if self.stopping {
                        Outcome::Stopped
                    } else if ok {
                        Outcome::Done
                    } else {
                        Outcome::Failed
                    };
                }
            }
        };
        tracing::info!(session = %self.id, ?outcome, "session ended");
        self.parts.listener_task.abort();
        let _ = std::fs::remove_file(&self.parts.sock);
        self.approvals.clear();
        self.out(WorkerMsg::SessionEnded {
            session: self.id.clone(),
            outcome,
        });
        end_bookkeeping(&self.ctx, &self.id);
    }

    async fn on_cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Input(b) => self.type_bytes(&b),
            Cmd::Deliver(text) => {
                // Other tasks' branches may have moved: refresh origin/* first.
                if let Some(url) = &self.git_url {
                    let _g = self.ctx.git_lock.lock().await;
                    if let Err(e) = git::fetch_heads(&self.ctx.repo(), url).await {
                        tracing::warn!(session = %self.id, error = %e, "fetch before a message failed");
                    }
                }
                // A permission dialog is open: its keys would answer it. Type after it closes.
                if self.approvals.is_empty() {
                    self.type_message(&text);
                } else {
                    self.held.push_back(text);
                }
            }
            Cmd::Decide { approval, allow } => match self.approvals.remove(&approval) {
                Some(p) => {
                    let _ = p.reply.send(events::permission_reply(allow));
                    self.set_state("working");
                    self.release_held();
                }
                None => {
                    tracing::info!(session = %self.id, %approval, "late or unknown decision ignored")
                }
            },
            Cmd::Snapshot => {
                let state = self
                    .screen
                    .lock()
                    .map(|p| p.screen().state_formatted())
                    .unwrap_or_default();
                if self.visible() {
                    send_screen(&self.ctx.outbox, &self.id, state.as_bytes());
                }
            }
            Cmd::Resize { cols, rows } => {
                let _ = self.parts.master.resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                });
                if let Ok(mut p) = self.screen.lock() {
                    p.set_size(nz(rows), nz(cols));
                }
            }
            Cmd::Stop => self.stop().await,
            Cmd::Pause(pause) => {
                os::pause_group(self.parts.pid, pause);
                self.set_state(if pause { "paused by you" } else { "working" });
            }
            Cmd::OwnTask(task) => {
                let branch = task.branch();
                match git::git(&self.parts.wt, &["branch", "-m", &branch]).await {
                    Ok(_) => {
                        self.parts.branch = branch;
                        self.task = Some(task);
                    }
                    Err(e) => self.step(
                        StepKind::Notice,
                        &format!("Cannot rename branch: {e}"),
                        None,
                    ),
                }
            }
            Cmd::OwnGit(url) => self.git_url = Some(url),
            // An answer for a call that timed out or was never made finds nothing.
            Cmd::Workers { id, ok, text } => {
                if let Some((_, reply)) = self.listing.remove(&id) {
                    let _ = reply.send(json!({"ok": ok, "text": text}).to_string());
                }
            }
        }
    }

    /// R-11: type a message like a person; Claude queues typed input while busy.
    fn type_message(&self, text: &str) {
        let clean: String = text
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        let _ = self.parts.pty.send(PtyOp::Bytes(clean.into_bytes()));
        let _ = self.parts.pty.send(PtyOp::Pause(400));
        let _ = self.parts.pty.send(PtyOp::Bytes(b"\r".to_vec()));
    }

    /// Type the messages held while an approval was open, once none is.
    fn release_held(&mut self) {
        if !self.approvals.is_empty() {
            return;
        }
        while let Some(t) = self.held.pop_front() {
            self.type_message(&t);
        }
    }

    /// A peer tool call. `list_workers` waits for the broker; the others answer now.
    fn on_peer(&mut self, v: &Value, reply: oneshot::Sender<String>) {
        if v[crate::mcp::PEER_KEY].as_str() == Some("list_workers") {
            if !self.visible() {
                let no = json!({"ok": false, "text": NOT_VISIBLE});
                let _ = reply.send(no.to_string());
                return;
            }
            // The MCP side gives up after its socket timeout; forget those calls.
            self.listing
                .retain(|_, (at, _)| at.elapsed() < crate::mcp::SOCK_TIMEOUT);
            if self.listing.len() >= MAX_LISTING {
                let no = json!({"ok": false, "text": "Too many list_workers calls at once"});
                let _ = reply.send(no.to_string());
                return;
            }
            self.next_list_id += 1;
            let id = self.next_list_id;
            self.listing.insert(id, (Instant::now(), reply));
            self.out(WorkerMsg::ListWorkers {
                session: self.id.clone(),
                id,
            });
            return;
        }
        let _ = reply.send(self.peer_now(v).to_string());
    }

    /// The sender is this session: nothing in `v` but `to` and `text` is read.
    fn peer_now(&self, v: &Value) -> Value {
        let reply = |ok: bool, text: String| json!({"ok": ok, "text": text});
        match v[crate::mcp::PEER_KEY].as_str() {
            Some("send") => {
                let to = v["to"].as_str().unwrap_or("").trim();
                let text = v["text"].as_str().unwrap_or("").trim();
                if to.is_empty() || text.is_empty() {
                    return reply(false, "`to` and `text` are required".into());
                }
                if text.len() > MAX_SCREEN_CHUNK {
                    return reply(false, "The message is too long".into());
                }
                if !self.visible() {
                    return reply(false, NOT_VISIBLE.into());
                }
                tracing::info!(session = %self.id, %to, "peer message");
                self.out(WorkerMsg::Say {
                    session: self.id.clone(),
                    to: to.into(),
                    text: text.into(),
                });
                reply(true, format!("Sent to {to}."))
            }
            Some("whoami") => {
                let me = json!({
                    "worker": self.ctx.tab.name(),
                    "session": self.id.0,
                    "task": self.task.as_ref().map(|t| t.0.clone()),
                    "branch": self.parts.branch,
                    "owned_paths": self.owned,
                });
                reply(true, me.to_string())
            }
            _ => reply(false, "unknown request".into()),
        }
    }

    async fn stop(&mut self) {
        if self.stopping {
            return;
        }
        self.stopping = true;
        self.set_state("stopping");
        os::kill_tree(self.parts.pid, STOP_GRACE).await;
        // Processes that left the tree (double fork, setsid) still carry the session's tag.
        let left = os::kill_tagged(SESSION_ENV, &self.id.0).await;
        if !left.is_empty() {
            tracing::warn!(session = %self.id, ?left, "processes left after stop");
        }
        // The waiter thread reports the exit; if it never does, end anyway.
        let tx = self.parts.events_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let _ = tx.send(Ev::Exited(false));
        });
    }

    async fn on_trust(&mut self) {
        // Only for worktrees this worker made; any other folder is a real trust decision. Compare
        // real paths, so a symlink out of the worktrees folder does not count.
        let root = self.ctx.worktrees().canonicalize().ok();
        let cwd = self.parts.wt.canonicalize().ok();
        let ours = match (root, cwd) {
            (Some(root), Some(cwd)) => cwd != root && cwd.starts_with(&root),
            _ => false,
        };
        if ours {
            tracing::info!(session = %self.id, "answering folder trust dialog");
            // The dialog defaults to "No, exit", and a key sent before it takes input is lost, so
            // Enter alone would quit claude. Move down, and press Enter only once the screen shows
            // "Yes" selected; repeat until the dialog is gone.
            let (pty, screen, id) = (self.parts.pty.clone(), self.screen.clone(), self.id.clone());
            tokio::spawn(async move {
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    match trust_dialog_state(&screen) {
                        TrustDialog::Gone => return,
                        TrustDialog::YesSelected => {
                            let _ = pty.send(PtyOp::Bytes(b"\r".to_vec()));
                        }
                        TrustDialog::NoSelected => {
                            let _ = pty.send(PtyOp::Bytes(b"\x1b[B".to_vec()));
                        }
                    }
                }
                tracing::warn!(session = %id, "folder trust dialog still open after 5 s");
            });
        } else {
            self.step(
                StepKind::Notice,
                "The agent asked to trust a folder this worker did not create; stopped.",
                None,
            );
            self.stop().await;
        }
    }

    async fn on_hook(&mut self, v: Value, reply: oneshot::Sender<String>) {
        if self.transcript.is_none() {
            self.transcript = v["transcript_path"].as_str().map(PathBuf::from);
        }
        let name = event_name(&v).to_string();
        match name.as_str() {
            "UserPromptSubmit" => {
                self.parts.watch_trust.store(false, Ordering::Relaxed);
                if self.first_prompt.is_none() {
                    self.first_prompt = v["prompt"].as_str().map(str::to_string);
                    if self.task.is_none()
                        && let Some(p) = &self.first_prompt
                    {
                        self.title = events::truncate(p.lines().next().unwrap_or(""), 60);
                    }
                }
                // A new prompt while an approval is open: the person rejected it in the tab.
                self.answered_in_tab_all(false);
                self.set_state("working");
            }
            "PreToolUse" => {
                self.parts.watch_trust.store(false, Ordering::Relaxed);
                self.pre.push_back(v.clone());
                if self.pre.len() > 64 {
                    self.pre.pop_front();
                }
            }
            "PermissionRequest" => {
                // No tool_use_id here: match the last PreToolUse with the same tool and input.
                let tool_use_id = self
                    .pre
                    .iter()
                    .rev()
                    .find(|p| {
                        p["tool_name"] == v["tool_name"] && p["tool_input"] == v["tool_input"]
                    })
                    .and_then(|p| p["tool_use_id"].as_str().map(str::to_string));
                let approval = ApprovalId(format!("a-{}", short_hex(6)));
                for s in events::to_steps(&v, now_ms()) {
                    self.out(WorkerMsg::Event {
                        session: self.id.clone(),
                        event: s,
                    });
                }
                if self.visible() {
                    self.out(WorkerMsg::PermissionAsk {
                        session: self.id.clone(),
                        approval: approval.clone(),
                        tool: events::tool_name(&v).to_string(),
                        summary: events::tool_summary(&v),
                    });
                    if self.approvals.is_empty() {
                        // Only lines written from now on can answer this approval.
                        self.transcript_pos = self
                            .transcript
                            .as_ref()
                            .and_then(|t| std::fs::metadata(t).ok())
                            .map_or(0, |m| m.len());
                    }
                    self.approvals
                        .insert(approval, Pending { tool_use_id, reply });
                    self.set_state("needs you");
                } else {
                    // An own session not yet known to the broker: the tab answers.
                    let _ = reply.send(String::new());
                }
                return;
            }
            "PostToolUse" => {
                let id = v["tool_use_id"].as_str();
                let hit: Vec<ApprovalId> = self
                    .approvals
                    .iter()
                    .filter(|(_, p)| p.tool_use_id.as_deref().is_some_and(|t| Some(t) == id))
                    .map(|(k, _)| k.clone())
                    .collect();
                for a in hit {
                    self.answered_in_tab(&a, true);
                }
                self.track_paths(&v);
            }
            _ => {}
        }
        for s in events::to_steps(&v, now_ms()) {
            self.out(WorkerMsg::Event {
                session: self.id.clone(),
                event: s,
            });
        }
        let _ = reply.send(String::new());
        if name == "Stop" && events::stop_is_idle(&v) {
            self.set_state("idle");
            let summary = v["last_assistant_message"]
                .as_str()
                .unwrap_or("")
                .to_string();
            self.finish(&summary).await;
        }
    }

    /// The tab answered approval `a` first: tell the website, release the held hook.
    fn answered_in_tab(&mut self, a: &ApprovalId, allowed: bool) {
        if let Some(p) = self.approvals.remove(a) {
            let _ = p.reply.send(String::new());
            self.out(WorkerMsg::PermissionAnsweredInTab {
                session: self.id.clone(),
                approval: a.clone(),
                allowed,
            });
            self.set_state("working");
            self.release_held();
        }
    }

    fn answered_in_tab_all(&mut self, allowed: bool) {
        let all: Vec<ApprovalId> = self.approvals.keys().cloned().collect();
        for a in all {
            self.answered_in_tab(&a, allowed);
        }
    }

    /// Look for a tab rejection in the transcript (SP-2): a JSON line written since the approval
    /// opened with `toolDenialKind: "user-rejected"` and a `tool_result` for the pending
    /// tool_use_id. Only while an approval is open.
    fn tail_transcript(&mut self) {
        let Some(path) = self.transcript.clone() else {
            return;
        };
        let Ok(mut f) = std::fs::File::open(&path) else {
            return;
        };
        use std::io::Seek;
        if f.seek(std::io::SeekFrom::Start(self.transcript_pos))
            .is_err()
        {
            return;
        }
        let mut s = String::new();
        if f.read_to_string(&mut s).is_err() {
            return;
        }
        let Some(last_nl) = s.rfind('\n') else {
            return;
        };
        self.transcript_pos += last_nl as u64 + 1;
        let mut rejected: Vec<String> = vec![];
        for l in s[..last_nl].lines() {
            let Ok(v) = serde_json::from_str::<Value>(l) else {
                continue;
            };
            if v["toolDenialKind"] != "user-rejected" {
                continue;
            }
            let ids = v["message"]["content"].as_array().into_iter().flatten();
            rejected.extend(ids.filter_map(|c| c["tool_use_id"].as_str().map(str::to_string)));
        }
        let hit: Vec<ApprovalId> = self
            .approvals
            .iter()
            .filter(|(_, p)| p.tool_use_id.as_ref().is_some_and(|t| rejected.contains(t)))
            .map(|(k, _)| k.clone())
            .collect();
        for a in hit {
            self.answered_in_tab(&a, false);
        }
    }

    /// Own session (F-8): the first file change registers it with the broker; later ones add paths.
    fn track_paths(&mut self, v: &Value) {
        let paths: Vec<String> = events::edited_paths(v)
            .into_iter()
            .map(|p| self.relative(&p))
            .collect();
        if !self.own {
            return;
        }
        let new: Vec<String> = paths
            .into_iter()
            .filter(|p| self.owned.insert(p.clone()))
            .collect();
        if new.is_empty() {
            return;
        }
        if !self.visible() {
            self.parts.visible.store(true, Ordering::Relaxed);
            if let Ok(mut l) = self.ctx.live.lock() {
                l.push(self.id.clone());
            }
            let title = if self.title.is_empty() {
                "Own session".to_string()
            } else {
                self.title.clone()
            };
            let _ = self.ctx.outbox.send(WorkerMsg::OwnSession {
                session: self.id.clone(),
                title,
                paths: new,
            });
        } else {
            self.out(WorkerMsg::OwnedPaths {
                session: self.id.clone(),
                paths: new,
            });
        }
    }

    fn relative(&self, p: &str) -> String {
        let path = Path::new(p);
        let wt = &self.parts.wt;
        let canon = wt.canonicalize().unwrap_or_else(|_| wt.clone());
        path.strip_prefix(wt)
            .or_else(|_| path.strip_prefix(&canon))
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_else(|_| p.to_string())
    }

    /// After a turn: commit and push if anything changed (F-2 step 5).
    async fn finish(&mut self, summary: &str) {
        if !self.visible() {
            return;
        }
        let title = self.title.clone();
        let res = git::commit_and_push(
            &self.parts.wt,
            &title,
            self.git_url.as_deref(),
            &self.parts.branch,
            self.last_pushed.as_deref(),
        )
        .await;
        match res {
            Ok(git::Finish::Nothing) => {}
            Ok(git::Finish::Pushed { head }) => {
                self.last_pushed = Some(head.clone());
                let summary = if summary.is_empty() {
                    title
                } else {
                    events::truncate(summary, events::MAX_TEXT)
                };
                self.out(WorkerMsg::Pushed {
                    session: self.id.clone(),
                    head,
                    summary,
                });
            }
            Ok(git::Finish::Refused { reason }) => self.step(StepKind::Notice, &reason, None),
            Err(e) => self.step(StepKind::Notice, &format!("Could not commit: {e}"), None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_are_exactly_these_rules() {
        let m = Path::new("/w/.muster");
        let p = permissions(m);
        let strs = |k: &str| -> Vec<String> {
            p[k].as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        assert_eq!(
            strs("allow"),
            [
                "Bash(git status)",
                "Bash(git diff)",
                "Bash(git diff --stat)",
                "Bash(git log --oneline -20)",
            ]
        );
        let mut want: Vec<String> = [
            "Bash(gh:*)",
            "Bash(git push:*)",
            "Bash(git remote:*)",
            "Bash(git config:*)",
            "Bash(git * --no-index*)",
            "Bash(git * --output*)",
            "Bash(git -c *)",
            "Bash(git * -c *)",
            "Bash(git * --exec-path*)",
            "Bash(git * --upload-pack*)",
            "Bash(git * --template*)",
        ]
        .map(String::from)
        .to_vec();
        for path in [
            "~/.ssh/**",
            "~/.aws/**",
            "~/.config/**",
            "~/Library/Keychains/**",
            "~/.muster/**",
            "//w/.muster/worker.json",
            "//w/.muster/worker.log",
            "//w/.muster/repo/**",
            "//w/.muster/sessions/**",
        ] {
            want.push(format!("Read({path})"));
            want.push(format!("Edit({path})"));
        }
        assert_eq!(strs("deny"), want);
        assert_eq!(p["blockReadsOutsideWorkingDirectories"], true);
        assert_eq!(p["blockWritesOutsideWorkingDirectories"], true);
        // No worktree is denied by name: the block keys cover the others.
        assert!(!p.to_string().contains("worktrees"));
    }

    #[test]
    fn settings_turn_attribution_off_and_args_accept_edits() {
        let s = session_settings(Path::new("/x/muster"), Path::new("/tmp/s"), json!({}));
        assert_eq!(s["attribution"], json!({"commit": "", "pr": ""}));
        assert!(s["hooks"]["Stop"].is_array());
        let a = agent_args(Path::new("/s.json"), Path::new("/m.json"), Some("go"));
        let i = a.iter().position(|x| x == "--permission-mode").unwrap_or(0);
        assert_eq!(a[i + 1], "acceptEdits");
    }

    #[test]
    fn env_never_carries_a_github_token_and_has_an_empty_gh_config() {
        // Even if a token name were allowlisted, it is not passed.
        assert!(ENV_ALLOW.iter().all(|k| !ENV_NEVER.contains(k)));
        let env = session_env(
            |k| Some(format!("v-{k}")),
            Path::new("/w/.muster/sessions/s-1/gh"),
        );
        let keys: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
        for k in ENV_NEVER {
            assert!(!keys.contains(k), "{k}");
        }
        assert!(env.contains(&(
            "GH_CONFIG_DIR".to_string(),
            "/w/.muster/sessions/s-1/gh".to_string()
        )));
    }

    #[test]
    fn preamble_says_who_pushes() {
        let p = preamble("muster/t-1");
        for want in [
            "branch muster/t-1",
            "Commit your work",
            "Muster pushes the branch and opens the pull request",
            "no git remote and no GitHub",
            "Do not install packages",
            "origin/muster/<task>",
            "muster send tool",
        ] {
            assert!(p.contains(want), "{want}");
        }
    }
}

#[cfg(test)]
mod trust_tests {
    use super::{TrustDialog, trust_dialog_from_text};

    #[test]
    fn reads_the_selected_trust_option() {
        let no = "Do you trust this folder?\n❯ 1. No, exit\n  2. Yes, I trust this folder";
        let yes = "Do you trust this folder?\n  1. No, exit\n❯ 2. Yes, I trust this folder";
        assert_eq!(trust_dialog_from_text(no), TrustDialog::NoSelected);
        assert_eq!(trust_dialog_from_text(yes), TrustDialog::YesSelected);
        assert_eq!(
            trust_dialog_from_text("fake agent ready"),
            TrustDialog::Gone
        );
    }
}
