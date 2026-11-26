//! `muster hook --sock <path>`: the command hook Claude Code runs for every event.
//!
//! Reads the event JSON on stdin, sends it plus `\n` to the worker's per-session socket, waits for
//! one reply and prints it. For `PermissionRequest` the worker holds the reply until the person
//! decides. No worker, or any error: print nothing and exit 0 (no decision, normal flow).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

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
    let line = input.trim().replace('\n', " ");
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
