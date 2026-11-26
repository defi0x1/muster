//! Repo tasks. `cargo xtask check-boundaries` enforces the workspace rules in
//! docs/spec/SPEC.md ("Rust: workspace layout and rules") on the dependency graph.
//! The clock and std::net half of rule 1 is enforced by clippy.toml in each pure crate.

use cargo_metadata::{DependencyKind, Metadata, MetadataCommand, PackageId};
use std::collections::{HashMap, HashSet};
use std::process::ExitCode;

/// Rule 1: these never touch the network or the clock directly.
const PURE: &[&str] = &["muster-proto"];

/// Crates that give direct network or clock access. A pure crate may not
/// depend on any of them, directly or through another crate.
const NET_OR_CLOCK: &[&str] = &[
    "tokio",
    "async-std",
    "smol",
    "mio",
    "socket2",
    "hyper",
    "hyper-util",
    "reqwest",
    "ureq",
    "quinn",
    "axum",
    "tower",
    "rustls",
    "tokio-rustls",
    "tungstenite",
    "tokio-tungstenite",
    "yamux",
    "octocrab",
    "object_store",
];

/// Rule 2: only these crates hold GitHub credentials.
const GITHUB_HOLDERS: &[&str] = &["muster-broker", "muster-git-proxy"];

/// Crates that can hold GitHub credentials. Only GITHUB_HOLDERS may depend on them directly.
const GITHUB_CREDENTIAL_CRATES: &[&str] = &["octocrab", "jsonwebtoken"];

/// Machine-side crates. They may never depend on a GITHUB_HOLDER, directly or not.
fn is_worker_side(name: &str) -> bool {
    name == "muster-worker"
}

/// The one binary. Every workspace crate except xtask must be reachable from it.
const BINARY: &str = "muster";

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("check-boundaries") => check_boundaries(),
        Some("build") => build(),
        _ => {
            eprintln!("usage: cargo xtask check-boundaries | build");
            ExitCode::FAILURE
        }
    }
}

/// Build the web UI, then the release binary that embeds it, so the embed is never stale.
fn build() -> ExitCode {
    let steps: [(&str, &[&str]); 3] = [
        ("pnpm", &["--dir", "web", "install", "--frozen-lockfile"]),
        ("pnpm", &["--dir", "web", "build"]),
        ("cargo", &["build", "--release", "-p", "muster"]),
    ];
    for (cmd, args) in steps {
        eprintln!("> {cmd} {}", args.join(" "));
        match std::process::Command::new(cmd).args(args).status() {
            Ok(s) if s.success() => {}
            Ok(s) => {
                eprintln!("`{cmd}` failed: {s}");
                return ExitCode::FAILURE;
            }
            Err(e) => {
                eprintln!("cannot run `{cmd}`: {e} (install Rust and pnpm, see README)");
                return ExitCode::FAILURE;
            }
        }
    }
    eprintln!("built target/release/muster");
    ExitCode::SUCCESS
}

fn check_boundaries() -> ExitCode {
    let meta = match MetadataCommand::new().exec() {
        Ok(meta) => meta,
        Err(e) => {
            eprintln!("cargo metadata failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(graph) = normal_deps(&meta) else {
        eprintln!("cargo metadata has no resolve graph");
        return ExitCode::FAILURE;
    };
    let name = |id: &PackageId| meta[id].name.to_string();
    let mut errors = Vec::new();

    for pkg in meta.workspace_packages() {
        let me = pkg.name.as_str();
        let reach = reachable(&graph, &pkg.id);

        if PURE.contains(&me) {
            for id in &reach {
                let dep = name(id);
                if NET_OR_CLOCK.contains(&dep.as_str()) {
                    errors.push(format!(
                        "{me} reaches `{dep}` (network or clock). Inject a trait instead."
                    ));
                }
            }
        }

        if !GITHUB_HOLDERS.contains(&me) {
            for id in graph.get(&pkg.id).into_iter().flatten() {
                let dep = name(id);
                if GITHUB_CREDENTIAL_CRATES.contains(&dep.as_str()) {
                    errors.push(format!(
                        "{me} depends on `{dep}`. Only {GITHUB_HOLDERS:?} hold GitHub credentials."
                    ));
                }
            }
        }

        if is_worker_side(me) {
            for id in &reach {
                let dep = name(id);
                if GITHUB_HOLDERS.contains(&dep.as_str()) {
                    errors.push(format!("{me} reaches `{dep}`. Workers never depend on the GitHub credential holders."));
                }
            }
        }
    }

    if let Some(bin) = meta
        .workspace_packages()
        .into_iter()
        .find(|p| p.name.as_str() == BINARY)
    {
        let reach = reachable(&graph, &bin.id);
        for pkg in meta.workspace_packages() {
            let me = pkg.name.as_str();
            if me != BINARY && me != "xtask" && !reach.contains(&pkg.id) {
                errors.push(format!("{me} is not reachable from the `{BINARY}` binary."));
            }
        }
    } else {
        errors.push(format!("no `{BINARY}` package in the workspace"));
    }

    if errors.is_empty() {
        println!("boundaries ok");
        ExitCode::SUCCESS
    } else {
        for e in &errors {
            eprintln!("boundary violation: {e}");
        }
        ExitCode::FAILURE
    }
}

/// Package -> its normal (non-dev, non-build) dependencies, from the resolved graph.
fn normal_deps(meta: &Metadata) -> Option<HashMap<PackageId, Vec<PackageId>>> {
    let resolve = meta.resolve.as_ref()?;
    let graph = resolve
        .nodes
        .iter()
        .map(|node| {
            let deps = node
                .deps
                .iter()
                .filter(|d| d.dep_kinds.iter().any(|k| k.kind == DependencyKind::Normal))
                .map(|d| d.pkg.clone())
                .collect();
            (node.id.clone(), deps)
        })
        .collect();
    Some(graph)
}

fn reachable(graph: &HashMap<PackageId, Vec<PackageId>>, start: &PackageId) -> HashSet<PackageId> {
    let mut seen = HashSet::new();
    let mut stack = graph.get(start).cloned().unwrap_or_default();
    while let Some(id) = stack.pop() {
        if seen.insert(id.clone()) {
            stack.extend(graph.get(&id).cloned().unwrap_or_default());
        }
    }
    seen
}
