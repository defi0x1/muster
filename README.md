# Muster

A website (the **broker**) plus a **worker** app on each of your own machines.
You chat with the **communicator**, a Claude or Codex session the broker runs. It splits work
across your machines, and every task comes back as a **pull request** on one GitHub repository.

The broker is plumbing, not a language model: relay, vault, policy, audit log, Git proxy and
storage for large files. The backbone is Rust.

> Status: **pre-build.** The spec and the prototype are not locked yet. There is no product code.

## Where things are
| Path | What |
|---|---|
| `docs/spec/SPEC.md` | The implementation spec: decisions, parts, data model, flows, requirements, crate map, spikes |
| `docs/adr/` | One Architecture Decision Record per **Decided** row of the spec's Decisions table |
| `docs/prototype/` | Clickable prototype. Open `prototype.built.html` in a browser (`#live` for the seeded mesh, `#spec` for the spec) |
| `docs/research/` | Research notes behind the decisions. Tagged [F]/[S]/[B]; notes, not facts |
| `CLAUDE.md` | Rules for agents and people working in this repo |

## Order of authority
1. The Decisions table in `docs/spec/SPEC.md` (only rows marked **Decided** are settled)
2. The prototype (behavior, layout, words)
3. The research notes

If two disagree, fix the lower one.

## Checks
Every pull request runs, and each must pass:
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo xtask check-boundaries`,
`cargo deny check` and `cargo audit`.

## Crates
Five crates for the first build (the module names inside follow the old crate plan, so a module
can be split back out when a spec feature needs it):

| Crate | What it is |
|---|---|
| `crates/proto` | Wire types, IDs and errors. No I/O. Types for the web UI come from here (ts-rs). |
| `crates/broker` | The website: relay, registry, policy, vault, audit, forge (GitHub and a fake for tests), API, SQLite. |
| `crates/git-proxy` | Smart-HTTP Git proxy with the ref policy. Separate because it is security-critical and fuzzed. |
| `crates/worker` | The worker process: pairing, pty sessions, worktrees, event channel. |
| `crates/muster` | The one binary: `muster broker`, `muster worker`, `muster attach`. |

`xtask` holds repo tasks. `web/` holds the SPA.

The boundary rules are enforced by `cargo xtask check-boundaries`, not just written down:
- `proto` never touches the network or the clock: its `clippy.toml` bans `Instant::now`,
  `SystemTime::now`, `thread::sleep` and `std::net`, and it may not reach `tokio`, `hyper` or
  another network crate.
- Only `broker` and `git-proxy` may depend on GitHub credential crates (`octocrab`, `jsonwebtoken`),
  and `worker` may not reach either of them.
- Every crate is reachable from the `muster` binary.

## Setup
Run `scripts/setup.sh` once after cloning. It installs the commit-msg hook that checks
messages against `docs/COMMIT-STYLE.md`.
