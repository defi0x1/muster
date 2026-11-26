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

The boundary rules from the spec are enforced, not just written down:
- `proto`, `broker-core`, `worker-core`, `cas` and `manifest` never touch the network or the clock.
  Their `clippy.toml` bans `Instant::now`, `SystemTime::now`, `thread::sleep` and `std::net`;
  `xtask` fails if they reach `tokio`, `hyper`, `quinn` or another network crate.
- Only `forge-github` and `git-proxy` may depend on GitHub credential crates (`octocrab`, `jsonwebtoken`),
  and no `worker-*` crate or `agent-sandbox` may depend on those two.

## Setup
Run `scripts/setup.sh` once after cloning. It installs the commit-msg hook that checks
messages against `docs/COMMIT-STYLE.md`.
