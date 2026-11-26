//! `muster broker | worker | doctor | hook | mcp`.

mod doctor;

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
        /// Use the fake forge (the default): a bare repository in <data>/fake-forge, copied once
        /// from this local Git repository, or empty with one commit when no path is given.
        #[arg(long, value_name = "REPO", num_args = 0..=1, default_missing_value = "", conflicts_with = "github")]
        fake_forge: Option<PathBuf>,
        /// Use the GitHub App in <data>/github-app.json (create it at /setup/github).
        #[arg(long)]
        github: bool,
        /// Keep the vault key in <data>/vault.key (mode 0600) instead of the macOS Keychain.
        #[arg(long)]
        vault_key_file: bool,
    },
    /// MCP server on stdio, started by an agent. Never started by hand.
    Mcp {
        /// The communicator's tools (list_workers, list_tasks, propose_plan, send).
        #[arg(long)]
        communicator: bool,
        /// One worker session's peer tools (send, whoami).
        #[arg(long)]
        session: bool,
        /// The session's socket, with --session.
        #[arg(long)]
        sock: Option<PathBuf>,
    },
    /// Run a worker in this terminal tab, for the current folder.
    Worker(muster_worker::Args),
    /// Check this Mac before the first run: claude, git, the port, the data and worker folders.
    Doctor(doctor::Args),
    /// Agent hook: forwards one event to the worker. Started by the agent, never by hand.
    Hook(muster_worker::HookArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    for d in muster_proto::LOG_QUIET {
        if let Ok(d) = d.parse() {
            filter = filter.add_directive(d);
        }
    }
    match cli.command {
        Command::Broker {
            port,
            data,
            fake_forge,
            github,
            vault_key_file,
        } => {
            tracing_subscriber::fmt().with_env_filter(filter).init();
            broker(port, data, fake_forge, github, vault_key_file).await
        }
        Command::Mcp {
            communicator,
            session,
            sock,
        } => {
            if session {
                // Nothing is logged: stdout is JSON-RPC and the tab may be in raw mode.
                let sock = sock.context("--session needs --sock")?;
                muster_worker::serve_session(sock).await?;
                return Ok(());
            }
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
        Command::Doctor(args) => {
            if !doctor::run(args) {
                std::process::exit(1);
            }
            Ok(())
        }
        Command::Hook(args) => {
            muster_worker::hook_main(args);
            Ok(())
        }
    }
}

async fn broker(
    port: u16,
    data: Option<PathBuf>,
    fake_forge: Option<PathBuf>,
    github: bool,
    vault_key_file: bool,
) -> anyhow::Result<()> {
    let data = match data {
        Some(d) => d,
        None => std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".muster").join("broker"))
            .context("HOME is not set; pass --data")?,
    };
    tokio::fs::create_dir_all(&data)
        .await
        .with_context(|| format!("creating {}", data.display()))?;
    let mut config = muster_broker::Config::new(data.clone());
    config.vault_key = if cfg!(target_os = "macos") && !vault_key_file {
        muster_broker::VaultKey::Keychain
    } else {
        muster_broker::VaultKey::File
    };
    config.forge = if github {
        let file = data.join("github-app.json");
        let settings = muster_broker::GitHubSettings::load(&file).await.with_context(|| {
            format!("no GitHub App yet: run `muster broker`, open http://127.0.0.1:{port}/setup/github")
        })?;
        std::sync::Arc::new(
            muster_broker::GitHubForge::open(settings, Default::default(), &data).await?,
        )
    } else {
        let source = fake_forge.filter(|p| !p.as_os_str().is_empty());
        std::sync::Arc::new(muster_broker::FakeForge::open(&data, source.as_deref()).await?)
    };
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
