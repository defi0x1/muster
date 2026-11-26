//! `muster hook --sock <path>`: the command hook Claude Code runs for every event.
//!
//! Reads the event JSON on stdin, adds the session's token (`$MUSTER_HOOK_TOKEN`), sends it plus
//! `\n` to the worker's per-session socket, waits for one reply and prints it. For `PermissionRequest` the worker holds the reply until the person
//! decides. No worker, or any error: print nothing and exit 0 (no decision, normal flow).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// The environment variable that carries the session's socket token to the agent, its hooks and
/// its MCP server.
pub(crate) const TOKEN_ENV: &str = "MUSTER_HOOK_TOKEN";
/// The field of every socket request that carries the token; the worker removes it.
pub(crate) const TOKEN_KEY: &str = "muster_token";

#[derive(Debug, Clone, clap::Args)]
pub struct HookArgs {
    /// The worker's socket for this session.
    #[arg(long)]
    pub sock: PathBuf,
}

/// Entry point for `muster hook`. Never fails the agent: errors mean "no decision".
pub fn hook_main(args: HookArgs) {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return;
    }
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(input.trim()) else {
        return;
    };
    let (Some(o), Ok(token)) = (v.as_object_mut(), std::env::var(TOKEN_ENV)) else {
        return;
    };
    o.insert(TOKEN_KEY.into(), token.into());
    let line = v.to_string();
    let Ok(mut s) = UnixStream::connect(&args.sock) else {
        return;
    };
    if writeln!(s, "{line}").is_err() {
        return;
    }
    let _ = s.shutdown(std::net::Shutdown::Write);
    let mut reply = String::new();
    let _ = s.read_to_string(&mut reply);
    if !reply.is_empty() {
        let mut out = std::io::stdout();
        let _ = out.write_all(reply.as_bytes());
        let _ = out.flush();
    }
}
