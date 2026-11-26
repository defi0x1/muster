//! The terminal tab: shows one session's live screen (raw mode, keys go to its pty) or a plain
//! status view. Ctrl-] cycles between them. Without a terminal (tests, pipes) it only prints the
//! connection lines, such as the pairing code.

use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard};

use muster_proto::SessionId;

pub type Screen = Arc<Mutex<vt100::Parser>>;

/// Ctrl-]: next view.
pub const SWITCH_KEY: u8 = 0x1d;

#[derive(Clone)]
struct Line {
    id: SessionId,
    title: String,
    state: String,
    screen: Screen,
}

#[derive(Clone, PartialEq)]
enum View {
    Status,
    Session(SessionId),
}

struct Inner {
    view: View,
    name: String,
    conn: String,
    note: String,
    sessions: Vec<Line>,
}

pub struct Tab {
    interactive: bool,
    inner: Mutex<Inner>,
}

impl Tab {
    pub fn new(interactive: bool, name: &str) -> Self {
        Self {
            interactive,
            inner: Mutex::new(Inner {
                view: View::Status,
                name: name.into(),
                conn: "Connecting to the broker…".into(),
                note: String::new(),
                sessions: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> Option<MutexGuard<'_, Inner>> {
        self.inner.lock().ok()
    }

    /// Connection state. Printed as a line without a terminal; shown in the status view with one.
    pub fn set_conn(&self, text: &str) {
        let Some(mut g) = self.lock() else { return };
        if g.conn == text {
            return;
        }
        g.conn = text.into();
        if !self.interactive {
            println!("{text}");
            return;
        }
        if g.view == View::Status {
            draw_status(&g);
        }
    }

    pub fn set_name(&self, name: &str) {
        if let Some(mut g) = self.lock() {
            g.name = name.into();
        }
    }

    /// The worker's name as the broker knows it.
    pub fn name(&self) -> String {
        self.lock().map(|g| g.name.clone()).unwrap_or_default()
    }

    /// A short line under the status (errors from key actions).
    pub fn note(&self, text: &str) {
        let Some(mut g) = self.lock() else { return };
        g.note = text.into();
        if !self.interactive {
            println!("{text}");
        } else if g.view == View::Status {
            draw_status(&g);
        }
    }

    pub fn upsert(&self, id: &SessionId, title: &str, state: &str, screen: &Screen) {
        let Some(mut g) = self.lock() else { return };
        match g.sessions.iter_mut().find(|l| &l.id == id) {
            Some(l) => {
                l.title = title.into();
                l.state = state.into();
            }
            None => g.sessions.push(Line {
                id: id.clone(),
                title: title.into(),
                state: state.into(),
                screen: screen.clone(),
            }),
        }
        if self.interactive && g.view == View::Status {
            draw_status(&g);
        }
    }

    pub fn remove(&self, id: &SessionId) {
        let Some(mut g) = self.lock() else { return };
        g.sessions.retain(|l| &l.id != id);
        if g.view == View::Session(id.clone()) {
            g.view = View::Status;
        }
        if self.interactive && g.view == View::Status {
            draw_status(&g);
        }
    }

    /// Live pty bytes from a session; written only if the tab shows that session.
    pub fn output(&self, id: &SessionId, bytes: &[u8]) {
        if !self.interactive {
            return;
        }
        let Some(g) = self.lock() else { return };
        if g.view == View::Session(id.clone()) {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
            let _ = out.flush();
        }
    }

    pub fn attached(&self) -> Option<SessionId> {
        match self.lock()?.view.clone() {
            View::Session(id) => Some(id),
            View::Status => None,
        }
    }

    /// Show a session (or the status view with `None`).
    pub fn show(&self, id: Option<&SessionId>) {
        let Some(mut g) = self.lock() else { return };
        g.view = match id {
            Some(id) if g.sessions.iter().any(|l| &l.id == id) => View::Session(id.clone()),
            _ => View::Status,
        };
        if !self.interactive {
            return;
        }
        match &g.view {
            View::Status => draw_status(&g),
            View::Session(id) => {
                let Some(line) = g.sessions.iter().find(|l| &l.id == id) else {
                    return;
                };
                let state = line
                    .screen
                    .lock()
                    .map(|p| p.screen().state_formatted())
                    .unwrap_or_default();
                let mut out = std::io::stdout().lock();
                let _ = write!(out, "\x1b[0m\x1b[2J\x1b[H{state}");
                let _ = out.flush();
            }
        }
    }

    /// Ctrl-]: status, then each session in turn, then status again.
    pub fn cycle(&self) {
        let next = {
            let Some(g) = self.lock() else { return };
            let ids: Vec<SessionId> = g.sessions.iter().map(|l| l.id.clone()).collect();
            match &g.view {
                View::Status => ids.first().cloned(),
                View::Session(cur) => {
                    let i = ids.iter().position(|x| x == cur);
                    i.and_then(|i| ids.get(i + 1).cloned())
                }
            }
        };
        self.show(next.as_ref());
    }
}

fn draw_status(g: &Inner) {
    let mut s = String::from("\x1b[0m\x1b[2J\x1b[H");
    s.push_str(&format!(
        "Muster worker: {}\r\n\r\n{}\r\n\r\n",
        g.name, g.conn
    ));
    if g.sessions.is_empty() {
        s.push_str("No sessions.\r\n");
    }
    for (i, l) in g.sessions.iter().enumerate() {
        s.push_str(&format!(
            "  {}. {}  {}  ({})\r\n",
            i + 1,
            l.title,
            l.state,
            l.id
        ));
    }
    if !g.note.is_empty() {
        s.push_str(&format!("\r\n{}\r\n", g.note));
    }
    s.push_str(
        "\r\nCtrl-] next session · n new session in this tab · q quit (stops all sessions)\r\n",
    );
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}
