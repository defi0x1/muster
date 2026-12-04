//! `muster mcp --session --sock <path>`: the peer tools for one agent session. A minimal MCP
//! server on stdio (JSON-RPC 2.0, one message per line) with three tools, `send`, `whoami` and
//! `list_workers`.
//!
//! Each tool call is one request on the session's worker socket (the same socket the hooks use).
//! Each request carries the session's token from `$MUSTER_HOOK_TOKEN`; the worker refuses any
//! other. The worker knows which session owns that socket, so the sender is never taken from the model:
//! only `to` and `text` are forwarded. stdout carries JSON-RPC only; nothing is logged here.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// Used when the client asks for a version we do not know.
const PROTOCOL_VERSION: &str = "2025-06-18";
const KNOWN_VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];
pub(crate) const SOCK_TIMEOUT: Duration = Duration::from_secs(10);

/// The key that marks a peer-tool request on the session socket (hook events never carry it).
pub(crate) const PEER_KEY: &str = "muster_peer";

/// `muster mcp --session`.
#[derive(Debug, Clone, clap::Args)]
pub struct McpArgs {
    /// Serve the peer tools of one worker session.
    #[arg(long)]
    pub session: bool,
    /// The worker's socket for this session.
    #[arg(long)]
    pub sock: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

/// Serve on stdin/stdout until stdin closes.
pub async fn serve_session(sock: PathBuf) -> Result<(), McpError> {
    serve(&sock, tokio::io::stdin(), tokio::io::stdout()).await
}

async fn serve(
    sock: &std::path::Path,
    input: impl tokio::io::AsyncRead + Unpin,
    mut output: impl tokio::io::AsyncWrite + Unpin,
) -> Result<(), McpError> {
    let mut lines = BufReader::new(input).lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle(sock, &req).await,
            Err(e) => Some(error(Value::Null, -32700, &format!("parse error: {e}"))),
        };
        if let Some(reply) = reply {
            let mut out = serde_json::to_vec(&reply)?;
            out.push(b'\n');
            output.write_all(&out).await?;
            output.flush().await?;
        }
    }
    Ok(())
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// One request. Notifications (no id) get no answer.
async fn handle(sock: &std::path::Path, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let version = asked
                .filter(|v| KNOWN_VERSIONS.contains(v))
                .unwrap_or(PROTOCOL_VERSION);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "muster", "version": env!("CARGO_PKG_VERSION")},
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = match call_tool(sock, name, &args).await {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            json!({"content": [{"type": "text", "text": text}], "isError": is_error})
        }
        _ => return Some(error(id, -32601, &format!("unknown method {method}"))),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn tools() -> Value {
    json!([
        {
            "name": "send",
            "description": "Send a message to another worker (by name), a session or task id, \
                or \"communicator\". It is queued if the target is away. You are the sender.",
            "inputSchema": {
                "type": "object",
                "properties": {"to": {"type": "string"}, "text": {"type": "string"}},
                "required": ["to", "text"],
            },
        },
        {
            "name": "list_workers",
            "description": "The person's workers: name, state, role and how many sessions \
                each runs. Use it to find a worker to ask, for example a reviewer.",
            "inputSchema": {"type": "object", "properties": {}},
        },
        {
            "name": "whoami",
            "description": "Your worker name, session, task id, branch and the paths your task owns.",
            "inputSchema": {"type": "object", "properties": {}},
        },
    ])
}

/// Ok(text) for the model, or Err(text) as a tool error it can read and fix.
async fn call_tool(sock: &std::path::Path, name: &str, args: &Value) -> Result<String, String> {
    // Build the request from known fields only: nothing else the model sends is passed on.
    let req = match name {
        "send" => {
            let field = |k: &str| {
                args.get(k)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| format!("`{k}` is required"))
            };
            json!({PEER_KEY: "send", "to": field("to")?, "text": field("text")?})
        }
        "whoami" => json!({PEER_KEY: "whoami"}),
        "list_workers" => json!({PEER_KEY: "list_workers"}),
        _ => return Err(format!("unknown tool {name}")),
    };
    let reply = tokio::time::timeout(SOCK_TIMEOUT, ask(sock, &req))
        .await
        .map_err(|_| "the worker did not answer in time".to_string())?
        .map_err(|e| format!("cannot reach the worker: {e}"))?;
    let text = reply
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(text)
    } else {
        Err(text)
    }
}

/// One JSON line out, one JSON reply back.
async fn ask(sock: &std::path::Path, req: &Value) -> Result<Value, McpError> {
    let mut req = req.clone();
    req[crate::hook::TOKEN_KEY] = std::env::var(crate::hook::TOKEN_ENV)
        .unwrap_or_default()
        .into();
    let mut s = UnixStream::connect(sock).await?;
    let mut line = serde_json::to_vec(&req)?;
    line.push(b'\n');
    s.write_all(&line).await?;
    s.shutdown().await?;
    let mut out = String::new();
    s.read_to_string(&mut out).await?;
    Ok(serde_json::from_str(&out)?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[tokio::test]
    async fn initialize_and_list_tools() {
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"send","arguments":{"to":"w"}}}"#,
            "\n"
        );
        let mut out = Vec::new();
        serve(
            std::path::Path::new("/nonexistent"),
            input.as_bytes(),
            &mut out,
        )
        .await
        .unwrap();
        let lines: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["result"]["protocolVersion"], "2025-06-18");
        let names: Vec<_> = lines[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["send", "list_workers", "whoami"]);
        assert_eq!(lines[2]["result"]["isError"], true);
        assert_eq!(
            lines[2]["result"]["content"][0]["text"],
            "`text` is required"
        );
    }
}
