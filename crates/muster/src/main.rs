//! `muster broker | worker | attach`.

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
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    match Cli::parse().command {
        Command::Broker { port, data } => broker(port, data).await,
    }
}

async fn broker(port: u16, data: Option<PathBuf>) -> anyhow::Result<()> {
    let data = match data {
        Some(d) => d,
        None => std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".muster").join("broker"))
            .context("HOME is not set; pass --data")?,
    };
    let broker = muster_broker::Broker::open(muster_broker::Config::new(data.clone()))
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
