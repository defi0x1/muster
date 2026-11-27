//! SQLite through sqlx. One table of JSON records keyed by kind and id; state is loaded into
//! memory at start and written through on every change.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

pub const WORKER: &str = "worker";
pub const TASK: &str = "task";
pub const SECRET: &str = "secret";
pub const PLAN: &str = "plan";
pub const APPROVAL: &str = "approval";
pub const MESSAGE: &str = "message";
pub const QUEUED: &str = "queued";
/// The communicator's conversation id (one per workspace).
pub const COMMUNICATOR: &str = "communicator";
/// The audit log's head (seq and hash) after the last batch written.
pub const AUDIT: &str = "audit";

#[derive(Clone)]
pub struct Db(SqlitePool);

impl Db {
    pub async fn open(path: &Path) -> Result<Self, sqlx::Error> {
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS records (
                kind TEXT NOT NULL,
                id TEXT NOT NULL,
                body TEXT NOT NULL,
                PRIMARY KEY (kind, id)
            )",
        )
        .execute(&pool)
        .await?;
        Ok(Self(pool))
    }

    pub async fn put<T: Serialize>(
        &self,
        kind: &str,
        id: &str,
        value: &T,
    ) -> Result<(), sqlx::Error> {
        let body = serde_json::to_string(value).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;
        sqlx::query("INSERT OR REPLACE INTO records (kind, id, body) VALUES (?, ?, ?)")
            .bind(kind)
            .bind(id)
            .bind(body)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    pub async fn delete(&self, kind: &str, id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM records WHERE kind = ? AND id = ?")
            .bind(kind)
            .bind(id)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    /// Every record of a kind, oldest first. Rows that no longer parse are skipped and logged.
    pub async fn all<T: DeserializeOwned>(&self, kind: &str) -> Result<Vec<T>, sqlx::Error> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT id, body FROM records WHERE kind = ? ORDER BY rowid")
                .bind(kind)
                .fetch_all(&self.0)
                .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, body)| match serde_json::from_str(&body) {
                Ok(v) => Some(v),
                Err(e) => {
                    tracing::warn!("skipping {kind} {id}: {e}");
                    None
                }
            })
            .collect())
    }
}
