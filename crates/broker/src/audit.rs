//! Append-only, hash-chained audit log with group commit.
//!
//! One writer task owns the file. Records are batched and written with one `sync_data` per batch:
//! a batch closes after 50 ms or 256 records, whichever comes first. Never one fsync per record
//! (spec, Performance). Each line is the [`AuditEvent`] plus `prev` and `hash`, where
//! `hash = blake3(prev || "\n" || json(event))`.
//!
//! The chain alone cannot show that its newest records were cut off, so after each batch the
//! writer stores the head (seq and hash) in the database; on open the log must reach that
//! record with that hash, or the broker does not start (T-22).

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use muster_proto::api::{AuditEvent, Live};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc, oneshot};

use crate::db::{self, Db};

const BATCH_RECORDS: usize = 256;
const BATCH_WINDOW: Duration = Duration::from_millis(50);
/// Events kept in memory for GET `/api/audit`.
const RECENT: usize = 10_000;
const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("line {line}: {reason}")]
    Broken { line: usize, reason: String },
    #[error("writer task failed")]
    Task,
    #[error(
        "{path} does not match the head the database recorded (record {want}, {why}): records \
         were removed or changed. Keep this log as evidence. To start anyway, move it aside and \
         remove the recorded head: sqlite3 <data>/broker.db \"DELETE FROM records WHERE kind='{kind}'\""
    )]
    Truncated {
        path: String,
        want: u64,
        why: String,
        kind: &'static str,
    },
}

/// The newest record on disk, kept in the database after each batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Head {
    pub seq: u64,
    pub hash: String,
}

const HEAD_ID: &str = "head";

#[derive(Serialize, Deserialize)]
struct Line {
    #[serde(flatten)]
    event: AuditEvent,
    prev: String,
    hash: String,
}

fn chain_hash(prev: &str, event: &AuditEvent) -> String {
    let mut h = blake3::Hasher::new();
    h.update(prev.as_bytes());
    h.update(b"\n");
    // Serializing a plain struct of strings and numbers cannot fail.
    h.update(&serde_json::to_vec(event).unwrap_or_default());
    h.finalize().to_hex().to_string()
}

struct Entry {
    actor: String,
    action: String,
    target: String,
    route: String,
    rule: Option<String>,
    detail: Option<String>,
    at_ms: u64,
}

enum Cmd {
    Record(Entry),
    Flush(oneshot::Sender<()>),
}

/// Handle to the audit writer.
pub struct Audit {
    tx: mpsc::Sender<Cmd>,
    recent: Arc<Mutex<VecDeque<AuditEvent>>>,
    flushes: Arc<AtomicU64>,
}

impl Audit {
    /// Open (or create) the log, check its chain against the head stored in `db` (if any), and
    /// start the writer task, which stores the new head in `db` after each batch.
    pub(crate) async fn open(
        path: PathBuf,
        live: broadcast::Sender<Live>,
        db: Option<Db>,
    ) -> Result<Self, AuditError> {
        let head = match &db {
            Some(db) => db
                .all::<Head>(db::AUDIT)
                .await
                .map_err(|e| AuditError::Io(std::io::Error::other(e)))?
                .into_iter()
                .next(),
            None => None,
        };
        let p = path.clone();
        let (tail, file) = tokio::task::spawn_blocking(move || {
            let tail = if p.exists() {
                read_chain(&p, head.as_ref())?
            } else {
                Tail::default()
            };
            if let Some(h) = &head {
                let why = if tail.seq < h.seq {
                    Some(format!("the log ends at record {}", tail.seq))
                } else if tail.at_head.as_deref() != Some(h.hash.as_str()) {
                    Some("the hash differs".to_string())
                } else {
                    None
                };
                if let Some(why) = why {
                    return Err(AuditError::Truncated {
                        path: p.display().to_string(),
                        want: h.seq,
                        why,
                        kind: db::AUDIT,
                    });
                }
            }
            let file = OpenOptions::new().create(true).append(true).open(&p)?;
            Ok::<_, AuditError>((tail, file))
        })
        .await
        .map_err(|_| AuditError::Task)??;

        let (tx, rx) = mpsc::channel(4096);
        let recent = Arc::new(Mutex::new(tail.recent));
        let flushes = Arc::new(AtomicU64::new(0));
        tokio::spawn(writer(
            rx,
            db,
            file,
            tail.seq,
            tail.hash,
            recent.clone(),
            flushes.clone(),
            live,
        ));
        Ok(Self {
            tx,
            recent,
            flushes,
        })
    }

    pub async fn record(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        route: &str,
        rule: Option<&str>,
        at_ms: u64,
    ) {
        let entry = Entry {
            actor: actor.into(),
            action: action.into(),
            target: target.into(),
            route: route.into(),
            rule: rule.map(Into::into),
            detail: None,
            at_ms,
        };
        if self.tx.send(Cmd::Record(entry)).await.is_err() {
            tracing::error!("audit writer is gone; record lost: {action} {target}");
        }
    }

    /// [`Audit::record`] with a short detail such as `approvals=3`.
    pub async fn record_detail(&self, actor: &str, action: &str, target: &str, detail: String) {
        let entry = Entry {
            actor: actor.into(),
            action: action.into(),
            target: target.into(),
            route: "kept".into(),
            rule: None,
            detail: Some(detail),
            at_ms: crate::now_ms(),
        };
        if self.tx.send(Cmd::Record(entry)).await.is_err() {
            tracing::error!("audit writer is gone; record lost: {action} {target}");
        }
    }

    /// [`Audit::record`] for callers that cannot await (the Git proxy's hook). Never blocks;
    /// the record is lost (and logged) only if the writer is 4096 records behind.
    pub fn record_now(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        route: &str,
        rule: Option<&str>,
        at_ms: u64,
    ) {
        let entry = Entry {
            actor: actor.into(),
            action: action.into(),
            target: target.into(),
            route: route.into(),
            rule: rule.map(Into::into),
            detail: None,
            at_ms,
        };
        if self.tx.try_send(Cmd::Record(entry)).is_err() {
            tracing::error!("audit writer is full or gone; record lost: {action} {target}");
        }
    }

    /// Wait until everything recorded so far is on disk.
    pub async fn flush(&self) {
        let (tx, rx) = oneshot::channel();
        if self.tx.send(Cmd::Flush(tx)).await.is_ok() {
            let _ = rx.await;
        }
    }

    /// Events with `seq > after`, at most `limit`, from memory.
    pub fn after(&self, after: u64, limit: usize) -> Vec<AuditEvent> {
        let recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        recent
            .iter()
            .filter(|e| e.seq > after)
            .take(limit)
            .cloned()
            .collect()
    }

    /// The last `limit` events that `keep` selects, oldest first, from memory.
    pub fn matching(&self, keep: impl Fn(&AuditEvent) -> bool, limit: usize) -> Vec<AuditEvent> {
        let recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<AuditEvent> = recent
            .iter()
            .rev()
            .filter(|e| keep(e))
            .take(limit)
            .cloned()
            .collect();
        out.reverse();
        out
    }

    /// How many batches were written and synced.
    pub fn flushes(&self) -> u64 {
        self.flushes.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
struct Tail {
    seq: u64,
    hash: String,
    recent: VecDeque<AuditEvent>,
    /// The hash of the record at the stored head's seq, when the log reaches it.
    at_head: Option<String>,
}

/// Check the whole chain of a log file. Returns the number of records. The chain alone does
/// not show a cut tail; [`Broker::open`](crate::Broker::open) also checks the stored head.
pub fn verify(path: &Path) -> Result<u64, AuditError> {
    read_chain(path, None).map(|t| t.seq)
}

fn read_chain(path: &Path, head: Option<&Head>) -> Result<Tail, AuditError> {
    let file = std::fs::File::open(path)?;
    let mut tail = Tail {
        seq: 0,
        hash: GENESIS.into(),
        recent: VecDeque::new(),
        at_head: None,
    };
    for (i, line) in BufReader::new(file).lines().enumerate() {
        let n = i + 1;
        let broken = |reason: &str| AuditError::Broken {
            line: n,
            reason: reason.into(),
        };
        let line: Line =
            serde_json::from_str(&line?).map_err(|e| broken(&format!("not a record: {e}")))?;
        if line.prev != tail.hash {
            return Err(broken("prev does not match the line before"));
        }
        if line.event.seq != tail.seq + 1 {
            return Err(broken("seq is out of order"));
        }
        if chain_hash(&line.prev, &line.event) != line.hash {
            return Err(broken("hash does not match the record"));
        }
        tail.seq = line.event.seq;
        if head.is_some_and(|h| h.seq == tail.seq) {
            tail.at_head = Some(line.hash.clone());
        }
        tail.hash = line.hash;
        tail.recent.push_back(line.event);
        if tail.recent.len() > RECENT {
            tail.recent.pop_front();
        }
    }
    Ok(tail)
}

#[allow(clippy::too_many_arguments)]
async fn writer(
    mut rx: mpsc::Receiver<Cmd>,
    db: Option<Db>,
    mut file: std::fs::File,
    mut seq: u64,
    mut hash: String,
    recent: Arc<Mutex<VecDeque<AuditEvent>>>,
    flushes: Arc<AtomicU64>,
    live: broadcast::Sender<Live>,
) {
    if hash.is_empty() {
        hash = GENESIS.into();
    }
    while let Some(first) = rx.recv().await {
        let deadline = tokio::time::Instant::now() + BATCH_WINDOW;
        let mut entries = Vec::new();
        let mut waiters = Vec::new();
        let mut next = Some(first);
        while let Some(cmd) = next.take() {
            match cmd {
                Cmd::Record(e) => entries.push(e),
                Cmd::Flush(w) => {
                    waiters.push(w);
                    break;
                }
            }
            if entries.len() >= BATCH_RECORDS {
                break;
            }
            next = tokio::time::timeout_at(deadline, rx.recv())
                .await
                .ok()
                .flatten();
        }

        let mut buf = Vec::new();
        let mut events = Vec::with_capacity(entries.len());
        for e in entries {
            seq += 1;
            let event = AuditEvent {
                seq,
                at_ms: e.at_ms,
                actor: e.actor,
                action: e.action,
                target: e.target,
                route: e.route,
                rule: e.rule,
                detail: e.detail,
            };
            let line = Line {
                hash: chain_hash(&hash, &event),
                prev: hash.clone(),
                event,
            };
            hash = line.hash.clone();
            if let Ok(s) = serde_json::to_vec(&line) {
                buf.extend_from_slice(&s);
                buf.push(b'\n');
            }
            events.push(line.event);
        }

        if !buf.is_empty() {
            let res = tokio::task::spawn_blocking(move || {
                let r = file.write_all(&buf).and_then(|()| file.sync_data());
                (file, r)
            })
            .await;
            match res {
                Ok((f, r)) => {
                    file = f;
                    if let Err(e) = r {
                        tracing::error!("audit write failed: {e}");
                    }
                }
                Err(e) => {
                    tracing::error!("audit writer panicked: {e}");
                    return;
                }
            }
            flushes.fetch_add(1, Ordering::Relaxed);
            if let Some(db) = &db {
                let head = Head {
                    seq,
                    hash: hash.clone(),
                };
                if let Err(e) = db.put(db::AUDIT, HEAD_ID, &head).await {
                    tracing::error!("storing the audit head: {e}");
                }
            }
        }

        {
            let mut r = recent.lock().unwrap_or_else(|e| e.into_inner());
            for ev in &events {
                r.push_back(ev.clone());
                if r.len() > RECENT {
                    r.pop_front();
                }
            }
        }
        for ev in events {
            let _ = live.send(Live::Audit(ev));
        }
        for w in waiters {
            let _ = w.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("muster-audit-{}-{name}", crate::random_hex(6)));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("audit.log")
    }

    async fn write(path: &Path, n: usize) -> Audit {
        let (live, _) = broadcast::channel(16);
        let audit = Audit::open(path.to_path_buf(), live, None).await.unwrap();
        for i in 0..n {
            audit
                .record(
                    "you",
                    "test",
                    &format!("t-{i}"),
                    "kept",
                    Some("r"),
                    i as u64,
                )
                .await;
        }
        audit.flush().await;
        audit
    }

    #[tokio::test]
    async fn chain_verifies_and_survives_reopen() {
        let path = temp_path("verify");
        write(&path, 10).await;
        assert_eq!(verify(&path).unwrap(), 10);
        let audit = write(&path, 5).await;
        assert_eq!(verify(&path).unwrap(), 15);
        assert_eq!(audit.after(12, 100).len(), 3);
    }

    #[tokio::test]
    async fn tampering_a_line_is_detected() {
        let path = temp_path("tamper");
        write(&path, 5).await;
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replacen("t-2", "t-9", 1)).unwrap();
        let err = verify(&path).unwrap_err();
        assert!(matches!(err, AuditError::Broken { line: 3, .. }), "{err}");

        // Deleting a line breaks the chain too.
        let path = temp_path("delete");
        write(&path, 5).await;
        let text = std::fs::read_to_string(&path).unwrap();
        let kept: Vec<&str> = text.lines().filter(|l| !l.contains("\"t-1\"")).collect();
        std::fs::write(&path, kept.join("\n") + "\n").unwrap();
        assert!(verify(&path).is_err());

        // A broker does not start on a broken log.
        let (live, _) = broadcast::channel(16);
        assert!(Audit::open(path, live, None).await.is_err());
    }

    #[tokio::test]
    async fn thousand_records_are_group_committed() {
        let path = temp_path("batch");
        let audit = write(&path, 1000).await;
        assert_eq!(verify(&path).unwrap(), 1000);
        let flushes = audit.flushes();
        // 256 per batch: about 4; never one per record.
        assert!(flushes <= 20, "{flushes} flushes for 1000 records");
    }
}
