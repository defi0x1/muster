//! Stand-alone `muster-worker worker|hook`, for tests and development. The product binary is
//! `muster`, which exposes the same two commands.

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
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().cmd {
        Command::Hook(a) => {
            muster_worker::hook_main(a);
            Ok(())
        }
        Command::Worker(a) => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?
            .block_on(muster_worker::run(a)),
    }
}
