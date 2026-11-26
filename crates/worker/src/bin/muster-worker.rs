//! Stand-alone `muster-worker worker|hook|mcp`, for tests and development. The product binary is
//! `muster`, which exposes the same commands.

use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    Worker(muster_worker::Args),
    Hook(muster_worker::HookArgs),
    Mcp(muster_worker::McpArgs),
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().cmd {
        Command::Hook(a) => {
            muster_worker::hook_main(a);
            Ok(())
        }
        Command::Mcp(a) => {
            anyhow::ensure!(a.session, "only `mcp --session` exists here");
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(muster_worker::serve_session(a.sock))?;
            Ok(())
        }
        Command::Worker(a) => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?
            .block_on(muster_worker::run(a)),
    }
}
