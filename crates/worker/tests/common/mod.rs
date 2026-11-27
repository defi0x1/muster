//! Test harness: a fake broker speaking the proto frames, a bare repository as the push target,
//! and the worker binary run as a child process with the fake agent.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use futures_util::{SinkExt, StreamExt};
use muster_proto::worker::{BrokerMsg, StartSession, WorkerMsg};
use muster_proto::{SessionId, TaskId, WorkerId};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

pub const T: Duration = Duration::from_secs(20);

pub struct FakeBroker {
    pub port: u16,
    pub pair: bool,
    rx: mpsc::UnboundedReceiver<WorkerMsg>,
    tx_slot: Arc<Mutex<Option<mpsc::UnboundedSender<BrokerMsg>>>>,
    task: Option<tokio::task::JoinHandle<()>>,
    pub seen: Vec<WorkerMsg>,
    /// How long `wait_for` waits.
    pub timeout: Duration,
}

impl FakeBroker {
    /// `pair`: answer an unknown key with PairPending("123-456") before Welcome.
    pub async fn start(port: u16, pair: bool) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::unbounded_channel();
        let tx_slot = Arc::new(Mutex::new(None));
        let task = tokio::spawn(serve(listener, tx, tx_slot.clone(), pair));
        Self {
            port,
            pair,
            rx,
            tx_slot,
            task: Some(task),
            seen: Vec::new(),
            timeout: T,
        }
    }

    pub fn url(&self) -> String {
        format!("ws://127.0.0.1:{}/worker", self.port)
    }

    /// Drop the listener and every connection, as if the broker process died.
    pub async fn kill(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
            let _ = t.await;
        }
        *self.tx_slot.lock().unwrap() = None;
    }

    /// Start again on the same port.
    pub async fn restart(&mut self) {
        self.kill().await;
        let listener = loop {
            match TcpListener::bind(("127.0.0.1", self.port)).await {
                Ok(l) => break l,
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        };
        let (tx, rx) = mpsc::unbounded_channel();
        self.rx = rx;
        self.task = Some(tokio::spawn(serve(
            listener,
            tx,
            self.tx_slot.clone(),
            self.pair,
        )));
    }

    pub fn send(&self, m: BrokerMsg) {
        let tx = self
            .tx_slot
            .lock()
            .unwrap()
            .clone()
            .expect("no worker connected");
        tx.send(m).unwrap();
    }

    /// Next frame matching `f` (others are kept in `seen`).
    pub async fn wait_for(&mut self, what: &str, f: impl Fn(&WorkerMsg) -> bool) -> WorkerMsg {
        let deadline = tokio::time::Instant::now() + self.timeout;
        loop {
            let m = tokio::time::timeout_at(deadline, self.rx.recv())
                .await
                .unwrap_or_else(|_| {
                    panic!(
                        "timed out waiting for {what}; seen: {:#?}",
                        self.seen
                            .iter()
                            .filter(|m| !matches!(m, WorkerMsg::Screen { .. }))
                            .collect::<Vec<_>>()
                    )
                })
                .expect("broker channel closed");
            self.seen.push(m.clone());
            if f(&m) {
                return m;
            }
        }
    }

    pub fn steps(&self, s: &SessionId) -> Vec<muster_proto::api::Step> {
        self.seen
            .iter()
            .filter_map(|m| match m {
                WorkerMsg::Event { session, event } if session == s => Some(event.clone()),
                _ => None,
            })
            .collect()
    }
}

async fn serve(
    listener: TcpListener,
    tx: mpsc::UnboundedSender<WorkerMsg>,
    slot: Arc<Mutex<Option<mpsc::UnboundedSender<BrokerMsg>>>>,
    pair: bool,
) {
    let mut conns = tokio::task::JoinSet::new();
    let known = Arc::new(Mutex::new(std::collections::HashSet::<String>::new()));
    while let Ok((stream, _)) = listener.accept().await {
        let (tx, slot, known) = (tx.clone(), slot.clone(), known.clone());
        conns.spawn(async move {
            let Ok(mut ws) = tokio_tungstenite::accept_async(stream).await else {
                return;
            };
            let recv =
                async |ws: &mut tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>| loop {
                    match ws.next().await {
                        Some(Ok(Message::Text(t))) => {
                            return Some(serde_json::from_str::<WorkerMsg>(t.as_str()).unwrap());
                        }
                        Some(Ok(_)) => continue,
                        _ => return None,
                    }
                };
            let send =
                async |ws: &mut tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
                       m: &BrokerMsg| {
                    ws.send(Message::Text(serde_json::to_string(m).unwrap().into()))
                        .await
                };
            let Some(hello) = recv(&mut ws).await else {
                return;
            };
            let WorkerMsg::Hello { public_key, .. } = hello.clone() else {
                panic!("first frame must be Hello, got {hello:?}");
            };
            tx.send(hello).unwrap();
            let nonce = [9u8; 32];
            send(
                &mut ws,
                &BrokerMsg::Challenge {
                    nonce: B64.encode(nonce),
                },
            )
            .await
            .unwrap();
            let Some(WorkerMsg::Proof { signature }) = recv(&mut ws).await else {
                return;
            };
            let vk: [u8; 32] = B64.decode(&public_key).unwrap().try_into().unwrap();
            let vk = VerifyingKey::from_bytes(&vk).unwrap();
            let sig = Signature::from_slice(&B64.decode(&signature).unwrap()).unwrap();
            if vk.verify(&nonce, &sig).is_err() {
                let _ = send(
                    &mut ws,
                    &BrokerMsg::Rejected {
                        reason: "bad signature".into(),
                    },
                )
                .await;
                panic!("worker signature did not verify");
            }
            tx.send(WorkerMsg::Proof { signature }).unwrap();
            let is_known = known.lock().unwrap().contains(&public_key);
            if pair && !is_known {
                send(
                    &mut ws,
                    &BrokerMsg::PairPending {
                        code: "123-456".into(),
                    },
                )
                .await
                .unwrap();
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            known.lock().unwrap().insert(public_key);
            send(
                &mut ws,
                &BrokerMsg::Welcome {
                    worker: WorkerId("w-test".into()),
                    name: "test".into(),
                },
            )
            .await
            .unwrap();
            let (out_tx, mut out_rx) = mpsc::unbounded_channel::<BrokerMsg>();
            *slot.lock().unwrap() = Some(out_tx);
            loop {
                tokio::select! {
                    m = recv(&mut ws) => match m {
                        Some(m) => { let _ = tx.send(m); }
                        None => break,
                    },
                    Some(m) = out_rx.recv() => {
                        if send(&mut ws, &m).await.is_err() { break; }
                    }
                }
            }
        });
    }
}

/// A bare repository with `main` holding one commit, plus a work folder for the worker.
pub struct Fixture {
    pub dir: tempfile::TempDir,
    pub bare: PathBuf,
    pub folder: PathBuf,
    pub logs: PathBuf,
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl Fixture {
    pub fn new() -> Self {
        Self::with_files(&[("README.md", "hello\n")])
    }

    pub fn with_files(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let seed = root.join("seed");
        std::fs::create_dir_all(&seed).unwrap();
        git(&seed, &["init", "-q", "-b", "main"]);
        for (p, c) in files {
            let f = seed.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, c).unwrap();
        }
        git(&seed, &["add", "-A"]);
        git(&seed, &["commit", "-q", "-m", "seed"]);
        let bare = root.join("bare.git");
        git(
            &root,
            &[
                "clone",
                "-q",
                "--bare",
                seed.to_str().unwrap(),
                bare.to_str().unwrap(),
            ],
        );
        let folder = root.join("work");
        let logs = root.join("logs");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&logs).unwrap();
        Self {
            dir,
            bare,
            folder,
            logs,
        }
    }

    pub fn git_url(&self) -> String {
        format!("file://{}", self.bare.display())
    }

    /// A log dir for one session's fake agent.
    pub fn log(&self, name: &str) -> PathBuf {
        let p = self.logs.join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    pub fn start(&self, id: &str, task: &str, prompt: &str) -> BrokerMsg {
        BrokerMsg::StartSession(StartSession {
            session: SessionId(id.into()),
            task: TaskId(task.into()),
            parent: None,
            title: format!("Task {task}"),
            prompt: prompt.into(),
            git_url: self.git_url(),
            base: "main".into(),
            owned_paths: vec![],
            lease: None,
            lease_env: None,
        })
    }
}

pub struct Worker {
    pub child: tokio::process::Child,
    pub stdout: Arc<Mutex<Vec<String>>>,
}

pub fn fake_agent_cmd() -> String {
    format!("{}/tests/fake_agent.sh", env!("CARGO_MANIFEST_DIR"))
}

impl Worker {
    pub fn spawn(folder: &Path, broker: &str, extra: &[&str], agent_cmd: &str) -> Self {
        Self::spawn_env(folder, broker, extra, agent_cmd, &[])
    }

    /// [`Worker::spawn`] with extra environment for the worker process itself.
    pub fn spawn_env(
        folder: &Path,
        broker: &str,
        extra: &[&str],
        agent_cmd: &str,
        env: &[(&str, &str)],
    ) -> Self {
        let mut cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_muster-worker"));
        cmd.args(["worker", "--broker", broker, "--folder"])
            .arg(folder)
            .args(extra)
            // `muster attach` sockets go next to the fixture, never in ~/.muster.
            .env("MUSTER_ATTACH_DIR", attach_dir(folder))
            .envs(env.iter().copied())
            .env("MUSTER_AGENT_CMD", agent_cmd)
            .env("CLAUDE_CODE_FOO", "leak")
            .env("GITHUB_TOKEN", "ghp_secret")
            .env("GH_TOKEN", "gho_secret")
            .env("MUSTER_LOG", "debug")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);
        let mut child = cmd.spawn().unwrap();
        let stdout = Arc::new(Mutex::new(Vec::new()));
        let out = child.stdout.take().unwrap();
        let lines = stdout.clone();
        tokio::spawn(async move {
            use tokio::io::AsyncBufReadExt;
            let mut r = tokio::io::BufReader::new(out).lines();
            while let Ok(Some(l)) = r.next_line().await {
                lines.lock().unwrap().push(l);
            }
        });
        Self { child, stdout }
    }

    /// SIGTERM, as when the tab closes; waits for a clean exit.
    pub async fn shutdown(mut self) {
        if let Some(pid) = self.child.id() {
            let _ = rustix::process::kill_process(
                rustix::process::Pid::from_raw(pid as i32).unwrap(),
                rustix::process::Signal::TERM,
            );
        }
        let st = tokio::time::timeout(Duration::from_secs(15), self.child.wait())
            .await
            .expect("worker did not exit")
            .unwrap();
        assert!(st.success(), "worker exit: {st:?}");
    }
}

pub fn alive(pid: i32) -> bool {
    rustix::process::Pid::from_raw(pid)
        .is_some_and(|p| rustix::process::test_kill_process(p).is_ok())
}

pub async fn wait_file(p: &Path) -> String {
    let deadline = tokio::time::Instant::now() + T;
    loop {
        if let Ok(s) = std::fs::read_to_string(p)
            && !s.is_empty()
        {
            return s;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no file {}",
            p.display()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub fn read_jsonl(p: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// Where a worker in `folder` listens for `muster attach` in tests.
pub fn attach_dir(folder: &Path) -> PathBuf {
    folder.parent().unwrap_or(folder).join("attach")
}
