//! OS-specific bits, in one place (macOS first; plain Unix calls, so Linux should follow).
//! Process-tree kill (SP-2 stop rule), tab raw mode, tab size, hook socket paths.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use rustix::process::{Pid, Signal};
use rustix::termios::{self, OptionalActions, Termios};

/// One process seen in a tree snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proc {
    pub pid: i32,
    pub pgid: i32,
}

/// `root` and every process under it (by parent pid), with their process groups.
/// Tool shells run in their own process groups, so killing claude's group is not enough (SP-2).
pub async fn snapshot_tree(root: i32) -> Vec<Proc> {
    let out = tokio::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,pgid="])
        .output()
        .await;
    let Ok(out) = out else {
        return vec![Proc {
            pid: root,
            pgid: root,
        }];
    };
    let mut kids: HashMap<i32, Vec<Proc>> = HashMap::new();
    let mut root_pgid = root;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let f: Vec<i32> = line
            .split_whitespace()
            .filter_map(|x| x.parse().ok())
            .collect();
        if let [pid, ppid, pgid] = f[..] {
            if pid == root {
                root_pgid = pgid;
            }
            kids.entry(ppid).or_default().push(Proc { pid, pgid });
        }
    }
    let mut res = vec![Proc {
        pid: root,
        pgid: root_pgid,
    }];
    let mut stack = vec![root];
    let mut seen = HashSet::from([root]);
    while let Some(p) = stack.pop() {
        for c in kids.get(&p).into_iter().flatten() {
            if seen.insert(c.pid) {
                res.push(*c);
                stack.push(c.pid);
            }
        }
    }
    res
}

fn alive(pid: i32) -> bool {
    Pid::from_raw(pid).is_some_and(|p| rustix::process::test_kill_process(p).is_ok())
}

/// Pause (SIGSTOP) or resume (SIGCONT) the agent's process group.
pub fn pause_group(root: i32, pause: bool) {
    if let Some(p) = Pid::from_raw(root) {
        let sig = if pause { Signal::STOP } else { Signal::CONT };
        let _ = rustix::process::kill_process_group(p, sig);
    }
}

/// The SP-2 stop rule: snapshot the tree, SIGTERM the agent's group, wait up to `grace`, then
/// SIGKILL every process group in the snapshot (and any process left whose group is ours).
pub async fn kill_tree(root: i32, grace: Duration) {
    let tree = snapshot_tree(root).await;
    let own = rustix::process::getpgrp().as_raw_nonzero().get();
    if let Some(p) = Pid::from_raw(root) {
        let _ = rustix::process::kill_process_group(p, Signal::TERM);
        // A paused group handles TERM only once it runs again.
        let _ = rustix::process::kill_process_group(p, Signal::CONT);
    }
    let deadline = tokio::time::Instant::now() + grace;
    while tokio::time::Instant::now() < deadline && tree.iter().any(|p| alive(p.pid)) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let groups: HashSet<i32> = tree.iter().map(|p| p.pgid).collect();
    for g in groups {
        if g > 1
            && g != own
            && let Some(p) = Pid::from_raw(g)
        {
            let _ = rustix::process::kill_process_group(p, Signal::KILL);
        }
    }
    for p in &tree {
        if (p.pgid <= 1 || p.pgid == own)
            && p.pid > 1
            && let Some(pid) = Pid::from_raw(p.pid)
        {
            let _ = rustix::process::kill_process(pid, Signal::KILL);
        }
    }
}

/// The pids of this user's processes whose environment holds `var=value` exactly. Uses
/// `ps -E` (macOS: environment after the command, for processes of the same user).
#[cfg(not(target_os = "linux"))]
pub async fn tagged(var: &str, value: &str) -> Vec<i32> {
    let uid = rustix::process::getuid().as_raw().to_string();
    let out = tokio::process::Command::new("ps")
        .args(["-E", "-ww", "-o", "pid=,command=", "-u", &uid])
        .output()
        .await;
    let Ok(out) = out else {
        return vec![];
    };
    let me = std::process::id() as i32;
    let tag = format!("{var}={value}");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let (pid, rest) = l.split_once(' ')?;
            let pid: i32 = pid.parse().ok()?;
            rest.split(' ').any(|w| w == tag).then_some(pid)
        })
        .filter(|p| *p > 1 && *p != me)
        .collect()
}

/// Linux (CI): `/proc/<pid>/environ`, readable for this user's own processes.
#[cfg(target_os = "linux")]
pub async fn tagged(var: &str, value: &str) -> Vec<i32> {
    let me = std::process::id() as i32;
    let tag = format!("{var}={value}");
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return vec![];
    };
    dir.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
        .filter(|p| *p > 1 && *p != me)
        .filter(|p| {
            std::fs::read(format!("/proc/{p}/environ"))
                .is_ok_and(|env| env.split(|b| *b == 0).any(|kv| kv == tag.as_bytes()))
        })
        .collect()
}

/// SIGKILL every process tagged `var=value` (see [`tagged`]) until none is left, a few rounds at
/// most. Catches what [`kill_tree`] cannot: children that double-forked away from the tree.
/// Returns the pids still alive.
pub async fn kill_tagged(var: &str, value: &str) -> Vec<i32> {
    for _ in 0..5 {
        let pids = tagged(var, value).await;
        if pids.is_empty() {
            return pids;
        }
        for p in pids {
            if let Some(pid) = Pid::from_raw(p) {
                let _ = rustix::process::kill_process(pid, Signal::KILL);
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tagged(var, value).await
}

/// A unix socket path for one session's hooks. macOS limits these to 104 bytes, so it lives in
/// `$TMPDIR` (or `/tmp` when that is too long), never inside a deep worktree path.
pub fn hook_socket_path(short: &str) -> PathBuf {
    let name = format!("mw-{short}.sock");
    let tmp = std::env::temp_dir().join(&name);
    if tmp.as_os_str().len() < 100 {
        tmp
    } else {
        PathBuf::from("/tmp").join(name)
    }
}

/// Saved tab settings, restored on exit and from the panic hook.
static SAVED: Mutex<Option<Termios>> = Mutex::new(None);

pub fn stdin_is_tty() -> bool {
    termios::isatty(rustix::stdio::stdin())
}

/// Put the tab in raw mode (keystrokes go straight to the attached session).
pub fn enter_raw_mode() -> std::io::Result<()> {
    let stdin = rustix::stdio::stdin();
    let orig = termios::tcgetattr(stdin)?;
    let mut raw = orig.clone();
    raw.make_raw();
    termios::tcsetattr(stdin, OptionalActions::Now, &raw)?;
    if let Ok(mut s) = SAVED.lock() {
        s.get_or_insert(orig);
    }
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        prev(info);
    }));
    Ok(())
}

/// Give the tab back its settings. Safe to call more than once.
pub fn restore_terminal() {
    let saved = SAVED.lock().ok().and_then(|mut s| s.take());
    if let Some(t) = saved {
        let _ = termios::tcsetattr(rustix::stdio::stdin(), OptionalActions::Now, &t);
    }
}

/// The tab's size as (cols, rows), if stdout is a terminal.
pub fn tab_size() -> Option<(u16, u16)> {
    let ws = termios::tcgetwinsize(rustix::stdio::stdout()).ok()?;
    (ws.ws_col > 0 && ws.ws_row > 0).then_some((ws.ws_col, ws.ws_row))
}
