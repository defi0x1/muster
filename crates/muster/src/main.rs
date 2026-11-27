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
    /// Watch a session's live screen from a terminal on its worker's computer. Ctrl-] for options:
    /// detach, or take control (typing then reaches the agent and is recorded).
    Attach {
        /// The session id, as the website shows it (s-…).
        session: String,
    },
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
        Command::Attach { session } => muster_worker::attach(session).await,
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
    // Held until the broker exits: one broker per data folder.
    let mut lock = lock_data(&data)?;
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
    write_port(&mut lock, port)?;
    broker.serve(listener, shutdown_signal()).await?;
    Ok(())
}

/// Ctrl-C in a terminal, or SIGTERM from the macOS app's stop path.
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut term) => {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        }
        Err(_) => {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}

const LOCK: &str = "broker.lock";

/// Take the data folder's lock, or say which port the broker that holds it serves.
fn lock_data(data: &std::path::Path) -> anyhow::Result<std::fs::File> {
    let path = data.join(LOCK);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => {
            let port = std::fs::read_to_string(&path).unwrap_or_default();
            let port = port.trim();
            if port.is_empty() {
                anyhow::bail!("Muster is already running for {}.", data.display())
            }
            anyhow::bail!(
                "Muster is already running on {port} for {}: open http://127.0.0.1:{port}",
                data.display()
            )
        }
        Err(std::fs::TryLockError::Error(e)) => {
            Err(e).with_context(|| format!("locking {}", path.display()))
        }
    }
}

/// The lock file says the port, for a second broker's message and for the macOS app.
fn write_port(lock: &mut std::fs::File, port: u16) -> anyhow::Result<()> {
    use std::io::{Seek, Write};
    lock.set_len(0)?;
    lock.seek(std::io::SeekFrom::Start(0))?;
    write!(lock, "{port}")?;
    lock.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_broker_on_the_same_data_folder_is_refused_with_the_port() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("muster-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let mut first = lock_data(&dir)?;
        write_port(&mut first, 7788)?;
        let Err(e) = lock_data(&dir) else {
            anyhow::bail!("the second lock was granted");
        };
        assert!(e.to_string().contains("already running on 7788"), "{e}");
        drop(first);
        lock_data(&dir)?;
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
