//! The broker (the website): relay, registry, policy, vault, audit, forge and the API.
//! Plumbing only, never a language model (ADR-002). Contract: `docs/design/alpha.md`.

mod api;
pub mod audit;
pub mod communicator;
mod db;
pub mod forge;
pub mod lease;
pub mod policy;
mod registry;
mod relay;
mod state;
mod web;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use muster_proto::api::{Live, Message};
use muster_proto::{MessageId, TaskId};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

pub use communicator::{Communicator, StubCommunicator};
pub use forge::{Forge, StubForge};

use audit::Audit;
use db::Db;
use state::State;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("audit: {0}")]
    Audit(#[from] audit::AuditError),
}

/// How to start a broker. `Config::new` uses the stub forge and the stub communicator.
pub struct Config {
    /// `~/.muster/broker/` by default: SQLite and the audit log.
    pub data_dir: PathBuf,
    pub forge: Arc<dyn Forge>,
    pub communicator: Arc<dyn Communicator>,
}

impl Config {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            forge: Arc::new(StubForge::default()),
            communicator: Arc::new(StubCommunicator),
        }
    }
}

/// A running broker. Cheap to clone.
#[derive(Clone)]
pub struct Broker(Arc<Shared>);

pub(crate) struct Shared {
    db: Db,
    audit: Audit,
    live: broadcast::Sender<Live>,
    state: Mutex<State>,
    forge: Arc<dyn Forge>,
    communicator: Arc<dyn Communicator>,
    /// The communicator's bearer token. It gets the communicator capability only (T-04).
    communicator_token: String,
    port: AtomicU16,
}

impl Broker {
    pub async fn open(config: Config) -> Result<Self, Error> {
        tokio::fs::create_dir_all(&config.data_dir).await?;
        let db = Db::open(&config.data_dir.join("broker.db")).await?;
        let (live, _) = broadcast::channel(1024);
        let audit = Audit::open(config.data_dir.join("audit.log"), live.clone()).await?;
        let state = State::load(&db).await?;
        Ok(Self(Arc::new(Shared {
            db,
            audit,
            live,
            state: Mutex::new(state),
            forge: config.forge,
            communicator: config.communicator,
            communicator_token: random_hex(32),
            port: AtomicU16::new(7777),
        })))
    }

    /// Serve the website, the API and the worker WebSocket until `shutdown` resolves.
    pub async fn serve(
        &self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), Error> {
        let addr = listener.local_addr()?;
        self.0.port.store(addr.port(), Ordering::Relaxed);
        tracing::info!("broker on http://{addr}");
        axum::serve(
            listener,
            self.router()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown)
        .await?;
        self.0.audit.flush().await;
        Ok(())
    }

    pub fn router(&self) -> axum::Router {
        api::router(self.clone())
    }

    /// The bearer token the communicator uses for the API (`authorization: Bearer ...`).
    pub fn communicator_token(&self) -> &str {
        &self.0.communicator_token
    }

    pub fn audit(&self) -> &Audit {
        &self.0.audit
    }

    /// The task a Git proxy secret belongs to (seam for the Git proxy, ADR-019).
    pub fn task_for_git_secret(&self, secret: &str) -> Option<TaskId> {
        self.state().secrets.get(secret).cloned()
    }

    /// Post a chat line, for example a reply from the communicator.
    pub async fn post_message(&self, from: &str, to: &str, text: &str) -> Message {
        let msg = Message {
            id: MessageId(new_id("m")),
            from: from.into(),
            to: to.into(),
            text: text.into(),
            queued: false,
            at_ms: now_ms(),
        };
        self.state().add_message(msg.clone());
        self.save_message(&msg).await;
        self.live(Live::Message(msg.clone()));
        msg
    }

    pub(crate) fn port(&self) -> u16 {
        self.0.port.load(Ordering::Relaxed)
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        // A poisoned lock means a panic while holding it; the data is still usable.
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn live(&self, event: Live) {
        // No subscribers is fine.
        let _ = self.0.live.send(event);
    }

    pub(crate) async fn record(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        route: &str,
        rule: Option<&str>,
    ) {
        self.0
            .audit
            .record(actor, action, target, route, rule, now_ms())
            .await;
    }

    pub(crate) async fn save<T: serde::Serialize>(&self, kind: &str, id: &str, value: &T) {
        if let Err(e) = self.0.db.put(kind, id, value).await {
            tracing::error!("saving {kind} {id}: {e}");
        }
    }

    pub(crate) async fn unsave(&self, kind: &str, id: &str) {
        if let Err(e) = self.0.db.delete(kind, id).await {
            tracing::error!("deleting {kind} {id}: {e}");
        }
    }

    pub(crate) async fn save_message(&self, msg: &Message) {
        self.save(db::MESSAGE, &msg.id.0, msg).await;
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn random_hex(bytes: usize) -> String {
    let mut out = String::with_capacity(bytes * 2);
    for _ in 0..bytes {
        out.push_str(&format!("{:02x}", rand::random::<u8>()));
    }
    out
}

/// A short id such as `t-3f9a1c`.
pub(crate) fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", random_hex(3))
}
