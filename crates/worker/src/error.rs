//! Errors inside the worker crate. `run` turns them into `anyhow` at the boundary.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("worker key: {0}")]
    Key(String),
    #[error("git {args}: {stderr}")]
    Git { args: String, stderr: String },
    #[error("pty: {0}")]
    Pty(String),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
