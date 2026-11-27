//! `muster attach <session>`: watch a session's live screen from another terminal on the same
//! computer as its worker (a computer-wide worker has no tab). Typing follows the website's rule
//! (F-9): only after taking control, with a confirmation, and the broker records it.
//!
//! Each worker listens on `~/.muster/attach/<pid>.sock` (folder 0700, socket 0600; the same user
//! only). The client sends one JSON line `{"session": "s-…"}`; the worker answers one JSON line,
//! then the screen as it is now, then the live pty bytes. The client then sends JSON lines:
//! `{"take": true|false}`, `{"keys": "<base64>"}` (ignored unless taken) and `{"redraw": true}`.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{Context, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use muster_proto::SessionId;
use muster_proto::worker::WorkerMsg;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, mpsc};

use crate::session::Cmd;
use crate::tab::Screen;

/// Ctrl-]: the attach menu (detach, take or give back control).
const MENU_KEY: u8 = 0x1d;

struct Entry {
    title: String,
    input: mpsc::UnboundedSender<Cmd>,
    screen: Screen,
    out: broadcast::Sender<Vec<u8>>,
}

/// The worker's sessions as `muster attach` sees them.
#[derive(Default)]
pub struct Hub {
    sessions: Mutex<HashMap<SessionId, Entry>>,
}

impl Hub {
    pub fn add(
        &self,
        id: &SessionId,
        title: &str,
        input: mpsc::UnboundedSender<Cmd>,
        screen: Screen,
    ) {
        if let Ok(mut m) = self.sessions.lock() {
            let (out, _) = broadcast::channel(256);
            m.insert(
                id.clone(),
                Entry {
                    title: title.into(),
                    input,
                    screen,
                    out,
                },
            );
        }
    }

    pub fn remove(&self, id: &SessionId) {
        if let Ok(mut m) = self.sessions.lock() {
            m.remove(id);
        }
    }

    /// Live pty bytes; sent only when someone is attached.
    pub fn output(&self, id: &SessionId, bytes: &[u8]) {
        if let Ok(m) = self.sessions.lock()
            && let Some(e) = m.get(id)
            && e.out.receiver_count() > 0
        {
            let _ = e.out.send(bytes.to_vec());
        }
    }

    fn open(&self, id: &SessionId) -> Option<Opened> {
        let m = self.sessions.lock().ok()?;
        let e = m.get(id)?;
        Some(Opened {
            title: e.title.clone(),
            input: e.input.clone(),
            screen: e.screen.clone(),
            out: e.out.subscribe(),
        })
    }
}

/// One attached client's view of a session.
struct Opened {
    title: String,
    input: mpsc::UnboundedSender<Cmd>,
    screen: Screen,
    out: broadcast::Receiver<Vec<u8>>,
}

/// `~/.muster/attach`, or MUSTER_ATTACH_DIR (tests).
pub fn dir() -> anyhow::Result<PathBuf> {
    if let Some(d) = std::env::var_os("MUSTER_ATTACH_DIR") {
        return Ok(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".muster").join("attach"))
}

/// The socket file; removed when dropped (the worker exits).
pub struct Listening(PathBuf);

impl Drop for Listening {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Listen for `muster attach` on this worker's socket.
pub fn serve(hub: Arc<Hub>, outbox: mpsc::UnboundedSender<WorkerMsg>) -> anyhow::Result<Listening> {
    let dir = dir()?;
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    let path = dir.join(format!("{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(client(stream, hub.clone(), outbox.clone()));
        }
    });
    Ok(Listening(path))
}

fn snapshot(screen: &Screen) -> Vec<u8> {
    let state = screen
        .lock()
        .map(|p| p.screen().state_formatted())
        .unwrap_or_default();
    let mut out = b"\x1b[0m\x1b[2J\x1b[H".to_vec();
    out.extend(state.into_bytes());
    out
}

async fn client(stream: UnixStream, hub: Arc<Hub>, outbox: mpsc::UnboundedSender<WorkerMsg>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    let Ok(Some(hello)) = lines.next_line().await else {
        return;
    };
    let session = serde_json::from_str::<Value>(&hello).ok().and_then(|v| {
        v.get("session")
            .and_then(Value::as_str)
            .map(|s| SessionId(s.into()))
    });
    let Some(Opened {
        title,
        input,
        screen,
        mut out,
    }) = session.as_ref().and_then(|s| hub.open(s))
    else {
        let _ = write.write_all(b"{\"ok\":false}\n").await;
        return;
    };
    let Some(session) = session else { return };
    let head = format!("{}\n", json!({ "ok": true, "title": title }));
    if write.write_all(head.as_bytes()).await.is_err() {
        return;
    }
    let (redraw_tx, mut redraw_rx) = mpsc::unbounded_channel::<()>();
    let _ = redraw_tx.send(());
    let writer = tokio::spawn(async move {
        loop {
            let bytes = tokio::select! {
                r = out.recv() => match r {
                    Ok(b) => b,
                    Err(broadcast::error::RecvError::Lagged(_)) => snapshot(&screen),
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                r = redraw_rx.recv() => match r {
                    Some(()) => snapshot(&screen),
                    None => break,
                },
            };
            if write.write_all(&bytes).await.is_err() {
                break;
            }
        }
    });
    let mut taken = false;
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(take) = v.get("take").and_then(Value::as_bool) {
            if take != taken {
                taken = take;
                let _ = outbox.send(WorkerMsg::AttachControl {
                    session: session.clone(),
                    taken,
                });
            }
        } else if let Some(keys) = v.get("keys").and_then(Value::as_str) {
            if taken && let Ok(b) = B64.decode(keys) {
                let _ = input.send(Cmd::Input(b));
            }
        } else if v.get("redraw").is_some() {
            let _ = redraw_tx.send(());
        }
    }
    if taken {
        let _ = outbox.send(WorkerMsg::AttachControl {
            session,
            taken: false,
        });
    }
    writer.abort();
}

/// The read side keeps its buffer: the screen may already be in it after the first line.
type Reader = BufReader<tokio::net::unix::OwnedReadHalf>;
type Writer = tokio::net::unix::OwnedWriteHalf;

/// Find the worker that runs `session` on this computer.
async fn connect(session: &str) -> anyhow::Result<(String, Reader, Writer)> {
    let dir = dir()?;
    let entries = std::fs::read_dir(&dir).map_err(|_| no_worker(session))?;
    for e in entries.flatten() {
        let Ok(s) = UnixStream::connect(e.path()).await else {
            continue;
        };
        let (r, mut w) = s.into_split();
        let hello = format!("{}\n", json!({ "session": session }));
        if w.write_all(hello.as_bytes()).await.is_err() {
            continue;
        }
        let mut r = BufReader::new(r);
        let mut line = String::new();
        if r.read_line(&mut line).await.is_err() {
            continue;
        }
        let v: Value = serde_json::from_str(&line).unwrap_or_default();
        if v.get("ok").and_then(Value::as_bool) == Some(true) {
            let title = v
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return Ok((title, r, w));
        }
    }
    Err(no_worker(session))
}

fn no_worker(session: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "No worker on this computer runs session {session}. Run `muster attach` on the computer of its \
         worker, or watch it on the website."
    )
}

/// `muster attach <session>`: the session's screen in this terminal until Ctrl-] then d.
pub async fn attach(session: String) -> anyhow::Result<()> {
    if !crate::os::stdin_is_tty() {
        bail!("muster attach needs a terminal");
    }
    let (title, read, mut write) = connect(&session).await?;
    crate::os::enter_raw_mode()?;
    let res = run_attached(&session, &title, read, &mut write).await;
    crate::os::restore_terminal();
    println!("\r\nDetached from {session}.");
    res
}

fn say(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "\r\n\x1b[7m[muster] {text}\x1b[0m\r\n");
    let _ = out.flush();
}

async fn send(write: &mut Writer, v: Value) -> bool {
    write.write_all(format!("{v}\n").as_bytes()).await.is_ok()
}

#[derive(PartialEq)]
enum Mode {
    Watching,
    Menu,
    Confirm,
    Control,
    ControlMenu,
}

async fn run_attached(
    session: &str,
    title: &str,
    mut read: Reader,
    write: &mut Writer,
) -> anyhow::Result<()> {
    use tokio::io::AsyncReadExt;
    {
        let mut out = std::io::stdout().lock();
        let _ = write!(
            out,
            "\x1b]0;muster attach {session} ({title}): Ctrl-] for options\x07"
        );
        let _ = out.flush();
    }
    let (key_tx, mut key_rx) = mpsc::unbounded_channel::<Vec<u8>>();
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
    let mut mode = Mode::Watching;
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        tokio::select! {
            n = read.read(&mut buf) => {
                let n = n.unwrap_or(0);
                if n == 0 {
                    say("The session ended or its worker stopped.");
                    return Ok(());
                }
                let mut out = std::io::stdout().lock();
                let _ = out.write_all(&buf[..n]);
                let _ = out.flush();
            }
            keys = key_rx.recv() => {
                let Some(keys) = keys else { return Ok(()) };
                match mode {
                    Mode::Watching | Mode::Control if keys.contains(&MENU_KEY) => {
                        let control = mode == Mode::Control;
                        say(if control {
                            "d detach · c give back control · any other key: back"
                        } else {
                            "d detach · c take control · any other key: back"
                        });
                        mode = if control { Mode::ControlMenu } else { Mode::Menu };
                    }
                    Mode::Watching => {} // Watching only: keys go nowhere.
                    Mode::Control => {
                        if !send(write, json!({ "keys": B64.encode(&keys) })).await {
                            return Ok(());
                        }
                    }
                    Mode::Menu | Mode::ControlMenu => {
                        let control = mode == Mode::ControlMenu;
                        match keys.first() {
                            Some(b'd') => {
                                if control {
                                    send(write, json!({ "take": false })).await;
                                }
                                return Ok(());
                            }
                            Some(b'c') if control => {
                                send(write, json!({ "take": false })).await;
                                mode = Mode::Watching;
                            }
                            Some(b'c') => {
                                say("Take control? Your typing goes to the agent and is recorded in the audit log. y/n");
                                mode = Mode::Confirm;
                                continue;
                            }
                            _ => mode = if control { Mode::Control } else { Mode::Watching },
                        }
                        send(write, json!({ "redraw": true })).await;
                    }
                    Mode::Confirm => {
                        if keys.first() == Some(&b'y') {
                            send(write, json!({ "take": true })).await;
                            mode = Mode::Control;
                        } else {
                            mode = Mode::Watching;
                        }
                        send(write, json!({ "redraw": true })).await;
                    }
                }
            }
        }
    }
}
