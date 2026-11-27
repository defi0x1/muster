//! Starts and stops the `muster` child processes: the broker, and at most one local worker.
//! No Tauri here, so the smoke test drives exactly what the menu bar does.

use std::fs::File;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};

/// The port terminal workers use by default (`muster worker`), so prefer it when free.
const DEFAULT_PORT: u16 = 7777;
const HEALTH_WAIT: Duration = Duration::from_secs(20);
/// The worker stops its sessions on SIGTERM (agents get their own TERM, wait, KILL).
const WORKER_GRACE: Duration = Duration::from_secs(10);
const BROKER_GRACE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub data: PathBuf,
    pub worker_folder: Option<PathBuf>,
    /// Keep the vault key in a file, not the Keychain. Only the smoke test sets it.
    pub vault_key_file: bool,
}

/// What the menu bar shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Running {
    Stopped,
    /// Port, and whether this app started it (a broker started elsewhere is only reused).
    Broker {
        port: u16,
        ours: bool,
    },
}

pub struct Supervisor {
    muster: PathBuf,
    path_env: String,
    broker: Option<Child>,
    worker: Option<Child>,
    running: Running,
}

impl Supervisor {
    pub fn new(muster: PathBuf, path_env: String) -> Self {
        Self {
            muster,
            path_env,
            broker: None,
            worker: None,
            running: Running::Stopped,
        }
    }

    pub fn running(&self) -> Running {
        self.running.clone()
    }

    /// Start the broker (or reuse the one already serving this data folder), then the worker.
    /// Err: lines to show in the window, never a crash.
    pub fn start(&mut self, o: &Options) -> Result<u16, Vec<String>> {
        if let Running::Broker { port, .. } = self.running {
            return Ok(port);
        }
        std::fs::create_dir_all(&o.data)
            .map_err(|e| vec![format!("Cannot create {}: {e}", o.data.display())])?;
        if let Some(port) = running_broker(&o.data) {
            self.running = Running::Broker { port, ours: false };
            return Ok(port);
        }
        let port = free_port().map_err(|e| vec![format!("No free port on 127.0.0.1: {e}")])?;
        let fixes = self.doctor(port, o);
        if !fixes.is_empty() {
            return Err(fixes);
        }

        let logs = o.data.join("logs");
        std::fs::create_dir_all(&logs)
            .map_err(|e| vec![format!("Cannot create {}: {e}", logs.display())])?;
        let mut cmd = self.command();
        cmd.arg("broker")
            .arg("--port")
            .arg(port.to_string())
            .arg("--data")
            .arg(&o.data);
        if o.data.join("github-app.json").exists() {
            cmd.arg("--github");
        }
        if o.vault_key_file {
            cmd.arg("--vault-key-file");
        }
        let log = logs.join("broker.log");
        let mut broker = spawn(cmd, &log)?;
        let deadline = Instant::now() + HEALTH_WAIT;
        loop {
            if health(port).is_some() {
                break;
            }
            if let Ok(Some(status)) = broker.try_wait() {
                let mut lines = vec![format!("The broker stopped ({status}).")];
                lines.extend(tail(&log, 5));
                return Err(lines);
            }
            if Instant::now() > deadline {
                stop(&mut broker, BROKER_GRACE);
                let mut lines = vec!["The broker did not answer in 20 seconds.".to_string()];
                lines.extend(tail(&log, 5));
                return Err(lines);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.broker = Some(broker);
        self.running = Running::Broker { port, ours: true };

        if let Some(folder) = &o.worker_folder {
            let mut cmd = self.command();
            cmd.arg("worker")
                .arg("--broker")
                .arg(format!("ws://127.0.0.1:{port}/worker"))
                .arg("--folder")
                .arg(folder);
            match spawn(cmd, &logs.join("worker.log")) {
                Ok(w) => self.worker = Some(w),
                Err(lines) => {
                    self.stop();
                    return Err(lines);
                }
            }
        }
        Ok(port)
    }

    /// Stop what this app started: the worker first (it ends its sessions), then the broker.
    /// A broker started elsewhere is left running.
    pub fn stop(&mut self) {
        if let Some(mut w) = self.worker.take() {
            stop(&mut w, WORKER_GRACE);
        }
        if let Some(mut b) = self.broker.take() {
            stop(&mut b, BROKER_GRACE);
        }
        self.running = Running::Stopped;
    }

    /// Notice a broker that exited by itself.
    pub fn refresh(&mut self) {
        if let Some(b) = self.broker.as_mut()
            && matches!(b.try_wait(), Ok(Some(_)))
        {
            self.stop();
        }
        if let Running::Broker { port, ours: false } = self.running
            && health(port).is_none()
        {
            self.running = Running::Stopped;
        }
    }

    /// `muster doctor`'s `fix:` lines. The worker folder line only counts when one was picked.
    fn doctor(&self, port: u16, o: &Options) -> Vec<String> {
        let mut cmd = self.command();
        cmd.arg("doctor")
            .arg("--port")
            .arg(port.to_string())
            .arg("--data")
            .arg(&o.data);
        if let Some(f) = &o.worker_folder {
            cmd.arg("--folder").arg(f);
        }
        let out = match cmd.stdin(Stdio::null()).stderr(Stdio::null()).output() {
            Ok(out) => out,
            Err(e) => return vec![format!("Cannot run {}: {e}", self.muster.display())],
        };
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.strip_prefix("fix:"))
            .map(str::trim)
            .filter(|l| o.worker_folder.is_some() || !l.starts_with("worker folder"))
            .map(String::from)
            .collect()
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.muster);
        cmd.env("PATH", &self.path_env);
        cmd
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Its own process group, so stop reaches everything it started.
fn spawn(mut cmd: Command, log: &Path) -> Result<Child, Vec<String>> {
    let file = File::options()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|e| vec![format!("Cannot open {}: {e}", log.display())])?;
    let err = file
        .try_clone()
        .map_err(|e| vec![format!("Cannot open {}: {e}", log.display())])?;
    cmd.stdin(Stdio::null())
        .stdout(file)
        .stderr(err)
        .process_group(0)
        .spawn()
        .map_err(|e| vec![format!("Cannot start muster: {e}")])
}

/// The worker's stop path: SIGTERM to the group, wait, then SIGKILL to the group.
fn stop(child: &mut Child, grace: Duration) {
    let pid = Pid::from_child(child);
    if matches!(child.try_wait(), Ok(Some(_))) {
        let _ = kill_process_group(pid, Signal::KILL);
        return;
    }
    let _ = kill_process_group(pid, Signal::TERM);
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // Anything left in the group (a stubborn agent) goes too.
    let _ = kill_process_group(pid, Signal::KILL);
    let _ = child.wait();
}

/// 7777 when free, else any free port. Both on 127.0.0.1 only.
fn free_port() -> std::io::Result<u16> {
    if TcpListener::bind((Ipv4Addr::LOCALHOST, DEFAULT_PORT)).is_ok() {
        return Ok(DEFAULT_PORT);
    }
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

/// A broker already holds this data folder's lock: its port, if it answers.
fn running_broker(data: &Path) -> Option<u16> {
    let path = data.join("broker.lock");
    let file = File::options().read(true).write(true).open(&path).ok()?;
    if file.try_lock().is_ok() {
        return None;
    }
    let port = std::fs::read_to_string(&path).ok()?.trim().parse().ok()?;
    health(port).map(|_| port)
}

/// GET /api/health: the number of connected workers when the broker answers.
pub fn health(port: u16) -> Option<usize> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(500)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(
        s,
        "GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    let (head, body) = out.split_once("\r\n\r\n")?;
    if !head.starts_with("HTTP/1.1 200") {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    v.get("workers")?.as_u64().map(|n| n as usize)
}

fn tail(log: &Path, n: usize) -> Vec<String> {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|l| l.to_string())
        .collect()
}

/// Apps opened from Finder get a short PATH; `claude` and `git` live in the login shell's PATH.
pub fn login_path() -> String {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let from_shell = Command::new(shell)
        .args(["-l", "-c", "printf %s \"$PATH\""])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let mut parts: Vec<String> = from_shell
        .split(':')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect();
    for p in [
        format!("{home}/.local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
        "/usr/sbin".into(),
        "/sbin".into(),
    ] {
        if !parts.contains(&p) {
            parts.push(p);
        }
    }
    parts.join(":")
}
