<div align="center">

# Muster

**Run a team of Claude Code agents on your own computers. Every task comes back as a pull request.**

[![CI](https://github.com/defi0x1/muster/actions/workflows/ci.yml/badge.svg)](https://github.com/defi0x1/muster/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey.svg)
![Status: alpha](https://img.shields.io/badge/status-alpha-orange.svg)

</div>

---

Muster is a local **broker** (a website on `127.0.0.1`) plus one **worker** process for each folder or
computer you give it. You chat with the **communicator**, a Claude session that the broker runs. It
splits your request into tasks that touch different files and hands each one to a worker. Every
worker runs its agent in its own Git worktree on its own branch, and each finished task comes back
as a **pull request** for you to review.

The broker is plumbing, not a language model: relay, policy, vault, audit log and a Git proxy,
written in Rust. Agents never get a GitHub token.

## Features

- **One chat, many agents.** Ask for something; the communicator proposes a plan, you approve it,
  and the tasks run in parallel on your workers.
- **A branch and a pull request per task.** Agents commit in their own worktree. Muster pushes
  through its Git proxy and opens the pull request; no agent can push to `main`.
- **You stay in control.** Approve tool calls from the website or the terminal tab, pause, resume,
  retry or stop a task, and take control of a live session from the browser or with
  `muster attach`.
- **Workers can work together.** A session can message another worker by name, for example to
  ask a reviewer. Every message goes through the broker and is audited.
- **Pairing without keys to copy.** A new worker shows a code in its terminal; you confirm the
  same code on the website. Each worker has its own ed25519 key and signs every connection.
- **The repository's own setup stays off.** Sessions run with the repository's hooks, env and MCP
  servers turned off, an allowlisted environment and exact permission rules.
- **Mac app.** A small menu bar app starts the broker and a worker for you.
- **Audit log.** Pairings, approvals, peer messages, take-control and pull requests are recorded.

## How it works

```
                 you (browser on 127.0.0.1)
                          │
                          ▼
   ┌──────────────────── broker ────────────────────┐
   │ communicator · relay · policy · vault · audit  │──── Git proxy ───▶ GitHub
   └───────┬─────────────────┬──────────────────┬───┘     (or a local fake forge)
           │ WebSocket       │                  │
           ▼                 ▼                  ▼
       worker A          worker B           worker C        one folder each
     Claude Code       Claude Code        Claude Code       one worktree and
     in a pty          in a pty           in a pty          branch per task
```

Read more in [`docs/engineering/architecture.md`](docs/engineering/architecture.md) and the
flows in [`docs/engineering/flows/`](docs/engineering/flows/).

## Quick start

**Requirements:** macOS, git 2.38 or newer, and [Claude Code](https://docs.claude.com/en/docs/claude-code)
signed in on this Mac. To build: Rust (stable) and pnpm.

**1. Build** (about a minute):

```sh
git clone https://github.com/defi0x1/muster.git && cd muster
cargo xtask build          # builds the website, then target/release/muster
export PATH="$PWD/target/release:$PATH"
```

**2. Check this Mac:**

```sh
mkdir -p ~/muster-workers/one && cd ~/muster-workers/one
muster doctor              # --login-check also tests the Claude sign-in
```

Every line should say `ok`. A `fix:` line says what to do.

**3. Start the broker** (leave this tab open):

```sh
muster broker --fake-forge ~/some/test-repo
```

Open <http://127.0.0.1:7777>. `--fake-forge` keeps pull requests in a local copy of the
repository, so nothing reaches GitHub. To use a real GitHub repository, follow
[`docs/engineering/setup.md`](docs/engineering/setup.md).

**4. Add a worker** in a new terminal tab, one tab and one empty folder per worker:

```sh
cd ~/muster-workers/one && muster worker
```

The tab prints a code. Confirm the same code on the website. The worker appears on Home, and you
can ask the communicator for your first task, for example *"Add a health check endpoint with a
test"*.

**Watch a session from a terminal** on the worker's computer: `muster attach <session>`.
Ctrl-] then `d` detaches; Ctrl-] then `c` takes control after a confirmation.

<details>
<summary><b>Troubleshooting</b></summary>

- **`binding 127.0.0.1:7777` fails:** another program uses the port. Check with `lsof -i :7777`,
  or run `muster broker --port 7778` and `muster worker --broker ws://127.0.0.1:7778/worker`.
- **No code appears on the website:** check the broker tab is still running and the worker uses
  the same port, then reload the page.
- **A task fails at once with "Not logged in":** run `claude` in a terminal and sign in (`/login`).
- **Merging fails on the fake forge:** git is older than 2.38. `brew install git`.
- **The worker folder is inside a repository, or is your home folder:** use an empty folder such
  as `~/muster-workers/one`. Each worker gets its own clone.
- Run `muster doctor` again: it checks all of these.

</details>

## Mac app

```sh
cargo xtask app            # builds target/app/Muster.app (unsigned)
open target/app/Muster.app
```

The first launch asks for a data folder (default `~/Library/Application Support/Muster`) and,
optionally, a worker folder. It runs `muster doctor`, starts the broker on 127.0.0.1 and shows the
website. The menu bar icon has Open Muster, the status, Start/Stop and Quit; closing the window
keeps Muster running. If a broker already runs on the same data folder, the app opens that one.
Design: [ADR-027](docs/product/adr/027-macos-app-tauri-shell.md).

## Status

Muster is **alpha** and runs locally on **macOS** only. What works and what does not is tracked in
[`docs/projects/alpha-local/status.md`](docs/projects/alpha-local/status.md). In short:

- **Claude Code only.** Codex is not supported yet.
- **No OS sandbox yet.** Workers on one computer run as the same user and are kept apart by folder,
  deny rules and approvals. **Do not point Muster at a repository that holds secrets.**
- **The GitHub path is tested against a local fake GitHub only** so far; `--fake-forge` is the
  tested way to try it.
- Not built yet: Linux and Windows, a cloud broker, several people sharing one broker, a shared
  storage layer, app signing and auto-update.
- Many Claude sessions at once use up your plan quota. Start with three workers.

## Security model

- The broker binds to `127.0.0.1` only. Workers connect over WebSocket and prove their ed25519
  key with a signed challenge on every connection. The broker, not the worker, sets who is
  calling.
- Workers never hold a GitHub token. They push through the broker's Git proxy with a per-task
  secret, and the proxy only accepts the task's own branch.
- Agent sessions start with an empty environment plus an allowlist, in a worktree the worker
  created, with the repository's hooks and MCP servers disabled.
- Text from workers and agents is passed to the communicator as untrusted.

Found a security problem? Please open a [private security advisory](https://github.com/defi0x1/muster/security/advisories/new)
rather than a public issue.

## Development

| Path | What |
|---|---|
| `crates/proto` | Wire types, IDs and errors. No I/O. The web UI's types are generated from here (ts-rs). |
| `crates/broker` | The website: relay, registry, policy, vault, audit, forge (GitHub and a fake), API, SQLite. |
| `crates/git-proxy` | Smart-HTTP Git proxy with the ref policy. Separate because it is security-critical and fuzzed. |
| `crates/worker` | The worker: pairing, pty sessions, worktrees, peer tools, `muster attach`. |
| `crates/muster` | The one binary: `muster broker`, `muster worker`, `muster doctor`, `muster attach`. |
| `app/` | The Tauri 2 Mac app (its own workspace, so Linux CI never builds it). |
| `web/` | The React website. |
| `xtask/` | Repo tasks: `build`, `app`, `e2e`, `check-boundaries`. |

Every push and pull request runs these checks, and each must pass:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask check-boundaries     # crate boundary rules, e.g. no GitHub credentials in the worker
cargo deny check
cd web && pnpm typecheck && pnpm test && pnpm build
```

`cargo xtask e2e` runs the whole owner test script on macOS with no manual step: the Mac app,
four workers, Playwright driving the website in Chrome, and scripted fake agents. It prints a
pass/fail table. See [`docs/engineering/ci_cd/README.md`](docs/engineering/ci_cd/README.md).

### Docs

| Path | What |
|---|---|
| [`docs/product/`](docs/product/) | What Muster must be: the [spec](docs/product/spec/SPEC.md), the [ADRs](docs/product/adr/) and a clickable prototype |
| [`docs/engineering/`](docs/engineering/README.md) | How it is built now: architecture, the contract, components, flows, CI |
| [`docs/projects/`](docs/projects/) | Work in flight, with plans, status and spikes |
| [`docs/audits/`](docs/audits/README.md) | Dated reviews of the design and the code |
| [`docs/research/`](docs/research/) | Notes behind the decisions |

The map and the rule for each folder are in [`docs/README.md`](docs/README.md).

## Contributing

Issues and pull requests are welcome. Before you start:

1. Run `scripts/setup.sh` once after cloning. It installs the commit-msg hook.
2. Commits are one short line like `add: worker enrollment token` or `fix: race in a worker test`,
   as described in [`docs/engineering/ci_cd/commit-style.md`](docs/engineering/ci_cd/commit-style.md).
3. The spec's Decisions table wins over everything else. A change that makes `docs/engineering/`
   wrong updates it in the same commit.
4. [`CLAUDE.md`](CLAUDE.md) holds the rules for agents and people working in this repo.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
