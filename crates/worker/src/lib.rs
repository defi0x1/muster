//! The worker process: pairing, pty sessions, worktrees and the event channel.
//!
//! `muster worker` ([`run`]) runs in a terminal tab inside a folder. `muster hook` ([`hook_main`])
//! is the command hook the agent runs; it forwards each event to the worker's session socket.

mod attach;
mod conn;
mod error;
mod events;
mod git;
mod hook;
mod identity;
mod lease;
mod mcp;
mod os;
mod session;
mod tab;

use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Context;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use muster_proto::SessionId;
use muster_proto::api::{Step, StepKind};
use muster_proto::worker::{BrokerMsg, Outcome, WorkerMsg};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;

pub use attach::attach;
pub use hook::{HookArgs, hook_main};
pub use mcp::{McpArgs, McpError, serve_session};

use crate::conn::{ConnCfg, ConnEvent};
use crate::session::{Cmd, Ctx, Handle, Spec};
use crate::tab::Tab;

/// `muster worker`.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// The broker's worker WebSocket.
    #[arg(long, default_value = "ws://127.0.0.1:7777/worker")]
    pub broker: String,
    /// The folder this worker serves (default: the current folder).
    #[arg(long)]
    pub folder: Option<PathBuf>,
    /// Name shown on the website (default: the folder name).
    #[arg(long)]
    pub name: Option<String>,
    /// Sessions that may run at once. More than 3 is untested.
    #[arg(long, default_value_t = 3)]
    pub slots: usize,
}

const CTRL_C: u8 = 0x03;

/// Run the worker until the tab closes (SIGINT/SIGHUP/SIGTERM) or the person quits.
pub async fn run(args: Args) -> anyhow::Result<()> {
    let folder = match args.folder {
        Some(f) => f,
        None => std::env::current_dir()?,
    }
    .canonicalize()
    .context("worker folder")?;
    let muster_dir = folder.join(".muster");
    std::fs::create_dir_all(&muster_dir)?;
    std::fs::set_permissions(&muster_dir, std::fs::Permissions::from_mode(0o700))?;
    let ignore = muster_dir.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "*\n")?;
    }
    init_logging(&muster_dir)?;
    let identity = Arc::new(identity::Identity::load_or_create(
        &muster_dir.join("worker.json"),
    )?);
    let name = args.name.clone().unwrap_or_else(|| {
        folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "worker".into())
    });
    tracing::info!(folder = %folder.display(), %name, "worker starting");

    let interactive = os::stdin_is_tty();
    let tab = Arc::new(Tab::new(interactive, &name));
    let (out_tx, out_rx) = mpsc::unbounded_channel();
    let (in_tx, mut in_rx) = mpsc::unbounded_channel();
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel();
    let (ended_tx, mut ended_rx) = mpsc::unbounded_channel();
    let live: conn::LiveSessions = Arc::new(Mutex::new(Vec::new()));

    let conn_task = tokio::spawn(conn::run_connection(
        ConnCfg {
            url: args.broker.clone(),
            identity,
            name: name.clone(),
            folder: folder.to_string_lossy().into_owned(),
        },
        out_rx,
        in_tx,
        ev_tx,
        live.clone(),
    ));

    let agent_cmd = match std::env::var("MUSTER_AGENT_CMD") {
        Ok(c) if !c.trim().is_empty() => c.split_whitespace().map(str::to_string).collect(),
        _ => vec!["claude".to_string()],
    };
    let ctx = Arc::new(Ctx {
        muster_dir,
        outbox: out_tx,
        tab: tab.clone(),
        hook_exe: std::env::current_exe()?,
        agent_cmd,
        git_lock: tokio::sync::Mutex::new(()),
        ended: ended_tx,
        live,
        attach: Arc::new(attach::Hub::default()),
    });
    // `muster attach <session>` from another terminal on this computer.
    let _attach = match attach::serve(ctx.attach.clone(), ctx.outbox.clone()) {
        Ok(l) => Some(l),
        Err(e) => {
            tracing::warn!(error = %e, "muster attach is not available");
            None
        }
    };

    // Keys from the tab, on a plain thread (stdin reads block).
    let (key_tx, mut key_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    if interactive {
        os::enter_raw_mode()?;
        tab.show(None);
        std::thread::spawn(move || {
            use std::io::Read;
            let mut stdin = std::io::stdin();
            let mut buf = [0u8; 1024];
            while let Ok(n) = stdin.read(&mut buf) {
                if n == 0 || key_tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
    } else {
        drop(key_tx);
    }

    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sighup = signal(SignalKind::hangup())?;
    let mut sigterm = signal(SignalKind::terminate())?;
    let mut winch = signal(SignalKind::window_change())?;
    let mut sessions: HashMap<SessionId, Handle> = HashMap::new();
    let mut keys_open = interactive;

    loop {
        tokio::select! {
            Some(ev) = ev_rx.recv() => on_conn_event(&tab, ev),
            Some(msg) = in_rx.recv() => on_broker(&ctx, &mut sessions, args.slots, msg),
            k = key_rx.recv(), if keys_open => match k {
                Some(k) => if on_keys(&ctx, &mut sessions, args.slots, &k) { break },
                None => keys_open = false,
            },
            Some(id) = ended_rx.recv() => {
                sessions.remove(&id);
                ctx.attach.remove(&id);
            }
            _ = winch.recv() => {
                if let (Some(id), Some((cols, rows))) = (tab.attached(), os::tab_size())
                    && let Some(h) = sessions.get(&id)
                {
                    let _ = h.cmd.send(Cmd::Resize { cols, rows });
                }
            }
            _ = sigint.recv() => break,
            _ = sighup.recv() => break,
            _ = sigterm.recv() => break,
        }
    }

    // Closing the tab stops every session the same way as a Stop from the website.
    tracing::info!(count = sessions.len(), "shutting down");
    for h in sessions.values() {
        let _ = h.cmd.send(Cmd::Stop);
    }
    let wait_all = async {
        while !sessions.is_empty() {
            match ended_rx.recv().await {
                Some(id) => {
                    sessions.remove(&id);
                    ctx.attach.remove(&id);
                }
                None => break,
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(10), wait_all).await;
    drop(sessions);
    drop(ctx);
    let _ = tokio::time::timeout(Duration::from_secs(2), conn_task).await;
    os::restore_terminal();
    if interactive {
        print!("\x1b[0m\r\nMuster worker stopped.\r\n");
    }
    Ok(())
}

fn init_logging(dir: &std::path::Path) -> anyhow::Result<()> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("worker.log"))?;
    let mut filter = tracing_subscriber::EnvFilter::try_from_env("MUSTER_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    for d in muster_proto::LOG_QUIET {
        if let Ok(d) = d.parse() {
            filter = filter.add_directive(d);
        }
    }
    // Never to the tab: raw mode would garble it.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init();
    Ok(())
}

fn on_conn_event(tab: &Tab, ev: ConnEvent) {
    match ev {
        ConnEvent::Connecting => tab.set_conn("Connecting to the broker…"),
        ConnEvent::PairPending(code) => {
            tab.set_conn(&format!("Confirm this code on the website: {code}"))
        }
        ConnEvent::Welcome { worker, name } => {
            tab.set_name(&name);
            tab.set_conn(&format!("Connected as {name} ({worker})."));
        }
        ConnEvent::Rejected(reason) => {
            tab.set_conn(&format!("The broker refused this worker: {reason}"))
        }
        ConnEvent::Disconnected(why) => tab.set_conn(&format!("Not connected: {why}. Retrying…")),
    }
}

fn notice(ctx: &Ctx, session: &SessionId, text: &str) {
    let _ = ctx.outbox.send(WorkerMsg::Event {
        session: session.clone(),
        event: Step {
            kind: StepKind::Notice,
            text: text.into(),
            tool: None,
            at_ms: 0,
        },
    });
}

fn spawn_session(ctx: &Arc<Ctx>, sessions: &mut HashMap<SessionId, Handle>, spec: Spec) {
    let (tx, rx) = mpsc::unbounded_channel();
    let screen = session::new_screen(spec.size.0, spec.size.1);
    // Listed in the tab now, so the tab can attach to it at once.
    ctx.tab.upsert(&spec.id, &spec.title, "starting", &screen);
    ctx.attach
        .add(&spec.id, &spec.title, tx.clone(), screen.clone());
    sessions.insert(spec.id.clone(), Handle { cmd: tx });
    tokio::spawn(session::start(ctx.clone(), spec, rx, screen));
}

fn pty_size() -> (u16, u16) {
    os::tab_size().unwrap_or((100, 40))
}

fn on_broker(
    ctx: &Arc<Ctx>,
    sessions: &mut HashMap<SessionId, Handle>,
    slots: usize,
    msg: BrokerMsg,
) {
    let route =
        |sessions: &HashMap<SessionId, Handle>, id: &SessionId, c: Cmd| match sessions.get(id) {
            Some(h) => {
                let _ = h.cmd.send(c);
            }
            None => tracing::info!(session = %id, "frame for an unknown session ignored"),
        };
    match msg {
        BrokerMsg::StartSession(s) => {
            if sessions.contains_key(&s.session) {
                return;
            }
            if sessions.len() >= slots {
                notice(
                    ctx,
                    &s.session,
                    &format!("This worker already runs {slots} sessions."),
                );
                let _ = ctx.outbox.send(WorkerMsg::SessionEnded {
                    session: s.session,
                    outcome: Outcome::Failed,
                });
                return;
            }
            let login = lease::Login::from_start(&s);
            spawn_session(
                ctx,
                sessions,
                Spec {
                    id: s.session,
                    task: Some(s.task),
                    title: s.title,
                    prompt: Some(s.prompt),
                    git_url: Some(s.git_url),
                    base: Some(s.base),
                    size: pty_size(),
                    owned_paths: s.owned_paths,
                    login,
                },
            );
        }
        BrokerMsg::Input { session, data } => {
            if let Ok(b) = B64.decode(data) {
                route(sessions, &session, Cmd::Input(b));
            }
        }
        BrokerMsg::Deliver {
            session,
            from,
            text,
        } => route(
            sessions,
            &session,
            Cmd::Deliver(delivered_text(&from, &text)),
        ),
        BrokerMsg::Decide {
            session,
            approval,
            allow,
        } => route(sessions, &session, Cmd::Decide { approval, allow }),
        BrokerMsg::Snapshot { session } => route(sessions, &session, Cmd::Snapshot),
        BrokerMsg::Resize {
            session,
            cols,
            rows,
        } => route(sessions, &session, Cmd::Resize { cols, rows }),
        BrokerMsg::Stop { session } => route(sessions, &session, Cmd::Stop),
        BrokerMsg::Pause { session } => route(sessions, &session, Cmd::Pause(true)),
        BrokerMsg::Resume { session } => route(sessions, &session, Cmd::Pause(false)),
        BrokerMsg::OwnSessionTask { session, task } => {
            route(sessions, &session, Cmd::OwnTask(task))
        }
        BrokerMsg::OwnSessionGit { session, git_url } => {
            route(sessions, &session, Cmd::OwnGit(git_url))
        }
        BrokerMsg::Workers {
            session,
            id,
            ok,
            text,
        } => route(sessions, &session, Cmd::Workers { id, ok, text }),
        BrokerMsg::Challenge { .. }
        | BrokerMsg::PairPending { .. }
        | BrokerMsg::Welcome { .. }
        | BrokerMsg::Rejected { .. } => {}
    }
}

/// What the agent sees for a Deliver. The person's own note (`You`) is typed as is; a message
/// from the communicator or a peer says who sent it (the broker sets `from`).
fn delivered_text(from: &str, text: &str) -> String {
    if from.is_empty() || from == "You" {
        text.to_string()
    } else {
        format!("[message from {from}] {text}")
    }
}

/// Keys from the tab. Returns true to quit.
fn on_keys(
    ctx: &Arc<Ctx>,
    sessions: &mut HashMap<SessionId, Handle>,
    slots: usize,
    keys: &[u8],
) -> bool {
    let mut rest = keys;
    while !rest.is_empty() {
        let (part, after) = match rest.iter().position(|&b| b == tab::SWITCH_KEY) {
            Some(i) => (&rest[..i], Some(&rest[i + 1..])),
            None => (rest, None),
        };
        if !part.is_empty() {
            match ctx.tab.attached() {
                Some(id) => {
                    if let Some(h) = sessions.get(&id) {
                        let _ = h.cmd.send(Cmd::Input(part.to_vec()));
                    }
                }
                None => {
                    for &k in part {
                        match k {
                            b'q' | CTRL_C => return true,
                            b'n' => {
                                if sessions.len() >= slots {
                                    ctx.tab.note(&format!(
                                        "This worker already runs {slots} sessions."
                                    ));
                                    continue;
                                }
                                let id = session::new_session_id();
                                let size = pty_size();
                                spawn_session(
                                    ctx,
                                    sessions,
                                    Spec {
                                        id: id.clone(),
                                        task: None,
                                        title: "Own session".into(),
                                        prompt: None,
                                        git_url: None,
                                        base: None,
                                        size,
                                        owned_paths: Vec::new(),
                                        login: Default::default(),
                                    },
                                );
                                ctx.tab.show(Some(&id));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        match after {
            Some(a) => {
                ctx.tab.cycle();
                rest = a;
            }
            None => break,
        }
    }
    false
}
