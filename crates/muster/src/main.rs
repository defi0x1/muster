//! `muster broker | worker | hook | mcp`.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "muster",
    version,
    about = "Muster: workers, tasks and pull requests"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the website on 127.0.0.1 (never another address).
    Broker {
        #[arg(long, default_value_t = 7777)]
        port: u16,
        /// Where SQLite and the audit log live. Default: ~/.muster/broker
        #[arg(long)]
        data: Option<PathBuf>,
    },
    /// MCP server on stdio, started by an agent. Never started by hand.
    Mcp {
        /// The communicator's tools (list_workers, list_tasks, propose_plan, send).
        #[arg(long)]
        communicator: bool,
    },
    /// Run a worker in this terminal tab, for the current folder.
    Worker(muster_worker::Args),
    /// Agent hook: forwards one event to the worker. Started by the agent, never by hand.
    Hook(muster_worker::HookArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    match cli.command {
        Command::Broker { port, data } => {
            tracing_subscriber::fmt().with_env_filter(filter).init();
            broker(port, data).await
        }
        Command::Mcp { communicator } => {
            // stdout carries JSON-RPC: logs go to stderr.
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_writer(std::io::stderr)
                .init();
            anyhow::ensure!(communicator, "only `muster mcp --communicator` exists yet");
            muster_broker::mcp::serve_from_env().await?;
            Ok(())
        }
        // The worker writes its own log file; the tab is in raw mode.
        Command::Worker(args) => muster_worker::run(args).await,
        Command::Hook(args) => {
            muster_worker::hook_main(args);
            Ok(())
        }
    }
}

async fn broker(port: u16, data: Option<PathBuf>) -> anyhow::Result<()> {
    let data = match data {
        Some(d) => d,
        None => std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".muster").join("broker"))
            .context("HOME is not set; pass --data")?,
    };
    let mut config = muster_broker::Config::new(data.clone());
    config.communicator = std::sync::Arc::new(muster_broker::ClaudeCommunicator::new(
        muster_broker::CommunicatorSettings::new(data.clone()),
    ));
    let broker = muster_broker::Broker::open(config)
        .await
        .with_context(|| format!("opening the broker in {}", data.display()))?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding {addr}"))?;
    broker
        .serve(listener, async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
