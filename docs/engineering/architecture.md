# Architecture

How Muster is built now, the Alpha local (macOS) build. The design it follows is
[`docs/product/spec/SPEC.md`](../product/spec/SPEC.md); this file describes the code, and the
[contract](contract.md) gives the wire and API details. Where the two disagree, the spec wins and
one of them is a bug.

Muster is one binary, `muster`. The broker is a website on `127.0.0.1:7777`. Each worker is a
`muster worker` process in its own folder, usually one terminal tab each, running Claude Code in
a pty it owns. The person chats with the communicator, a Claude session the broker runs. The
communicator proposes a plan, the person approves it, and each task runs on one worker, on its
own branch, and comes back as a pull request. The broker is plumbing, not a language model
(ADR-002): it relays, keeps the vault, checks policy, records the audit log and proxies Git.

## The system in one picture

```mermaid
flowchart LR
  subgraph Mac["The person's Mac"]
    Browser["Browser or Muster.app<br/>(React SPA)"]
    subgraph Broker["muster broker  127.0.0.1:7777"]
      API["API and SSE<br/>/api"]
      Relay["Relay and registry<br/>WS /worker"]
      Comm["Communicator<br/>claude -p per turn"]
      GitP["Git proxy<br/>/git/{secret}"]
      Lease["Credential proxy<br/>/lease/anthropic"]
      Store[("SQLite, audit log,<br/>vault")]
    end
    subgraph W1["muster worker  (one per folder)"]
      Conn["Connection<br/>and sessions"]
      Agent["claude in a pty<br/>in a worktree"]
      Hook["muster hook<br/>muster mcp"]
    end
  end
  Forge["Forge<br/>GitHub App or fake forge"]
  Anthropic["Anthropic API"]

  Browser <-- "REST, SSE, screen WS" --> API
  API --- Relay
  API --- Comm
  Comm -- "muster mcp --communicator<br/>(/api/c/*)" --> API
  Relay <-- "JSON frames over WebSocket<br/>signed challenge on connect" --> Conn
  Conn --- Agent
  Agent -- "hook events,<br/>peer tools" --> Hook
  Hook -- "unix socket" --> Conn
  Agent -- "git push with the task's secret" --> GitP
  GitP -- "ref policy, pack scan,<br/>token added" --> Forge
  Agent -. "stage 2 login only" .-> Lease
  Lease -.-> Anthropic
  API --- Store
  Relay --- Store
```

Every arrow into the broker stays on localhost. Traffic leaves the Mac only for the forge (GitHub,
when it is configured) and for Anthropic, from the agents and the communicator.

## Processes

| Process | Started by | What it does | Docs |
|---|---|---|---|
| `muster broker` | The person, or the Mac app | Serves the website, the API, the worker WebSocket, the Git proxy and the credential proxy on 127.0.0.1 only. Takes `<data>/broker.lock`, so one broker per data folder | [broker](broker/README.md) |
| `claude -p` (communicator) | The broker, once per chat turn | The communicator. Runs in `<data>/communicator/` with no built-in tools; its only tools are `muster mcp --communicator` | [broker](broker/README.md) |
| `muster worker` | The person, in a terminal tab inside a folder | Pairs with the broker, keeps one WebSocket, runs up to `--slots` sessions (default 3), shows one session's screen in the tab | [worker](worker/README.md) |
| `claude` (a session) | The worker, in a pty, in the task's worktree | The agent doing the task | [worker](worker/README.md) |
| `muster hook` | Claude Code, for every hook event | Forwards the event to the worker over the session's unix socket | [worker](worker/README.md) |
| `muster mcp --session` | Claude Code, as an MCP server | The session's peer tools (`send`, `whoami`) | [worker](worker/README.md) |
| `muster attach <session>` | The person, in another terminal on the worker's computer | Watches a session's screen from the worker's local socket; can take control | [worker](worker/README.md) |
| `muster doctor` | The person, or the Mac app on first launch | Checks claude, git, the port and the folders; prints one `fix:` line per problem | [ci_cd](ci_cd/README.md) |
| `Muster.app` | The person | A Tauri shell: starts or reuses the broker and one worker, shows the website, adds a menu bar item | [app](app/README.md) |

## Trust boundaries

| Boundary | What holds it |
|---|---|
| Browser to broker | Every route answers only `Host: 127.0.0.1:<port>` or `localhost:<port>` (DNS rebinding). A sign-in cookie; every non-GET needs `x-muster: 1`; WebSocket upgrades check `Origin`. |
| Worker to broker | An ed25519 key in `<folder>/.muster/worker.json` (mode 0600). A signed challenge on every connection; an unknown key needs a code confirmed on the website. The worker id is bound to the connection, and a frame can never name its sender. |
| Communicator to broker | Its own token, valid only on `/api/c/*`. Plans are checked by broker code before the person sees them. |
| Agent to Git | The agent holds only a per-task secret in its remote URL. The proxy allows `refs/heads/muster/{task}` and nothing else, and adds the forge credential itself. No GitHub token ever reaches a worker. |
| Agent to its login | Stage 1: the computer's own Claude login. Stage 2: a per-session bearer for the broker's credential proxy, so the real token stays in the vault. The fallback mode (`BrokerEnv`) sends the token itself to the worker. Leases have no expiry; they end when revoked. |
| Agent to the computer | No sandbox yet (CLAUDE.md). The cwd is the worktree and the environment is an allowlist. Workers share one OS user and are kept apart by folder only (an accepted risk). |

## Where state lives

| What | Where | Written by |
|---|---|---|
| Workers, tasks, sessions, plans, approvals, messages | `<data>/broker.db` (SQLite, one table of JSON records), loaded into memory at start | Broker |
| Audit log | `<data>/audit.log`, append-only and hash-chained, group commit; its head is also stored in the database | Broker |
| Vault (the lendable Claude token) | `<data>/vault.json`, encrypted; the key in the macOS Keychain or `<data>/vault.key` | Broker |
| GitHub App and installation | `<data>/github-app.json`, `<data>/github-app.pem` (the App key) and `<data>/github-installation.json`, plain files with mode 0600, not in the vault | Broker (`/setup/github`) |
| Fake forge | `<data>/fake-forge/repo.git` (bare repository) | Broker and the Git proxy |
| Communicator | `<data>/communicator/` (its working folder) and `<data>/communicator-mcp.json` | Broker |
| Worker key | `<folder>/.muster/worker.json` (0600) | Worker |
| Clone and worktrees | `<folder>/.muster/`, one worktree per task on `muster/{task}` | Worker |
| Session steps | Broker memory only, the last 500 per session (`STEPS_KEPT`) | Broker |
| Session screens | Worker memory only: the current screen and 1000 lines of scrollback. Only the current screen is sent to the website and to `muster attach` | Worker |

`<data>` is `~/.muster/broker` by default, or the folder the Mac app was given.

## How a task moves

1. The person writes in chat. The broker hands the line to the communicator.
2. The communicator calls `propose_plan`. The broker checks it and shows the plan.
3. The person approves. The broker creates one task per step and a secret for each, and sends
   `StartSession` to the chosen worker.
4. The worker makes a worktree on `muster/{task}` and starts `claude` in a pty with hooks pointed
   at its socket. Steps and permission prompts flow back as frames; the website and the tab show
   them.
5. When the agent is done, the worker commits and pushes through the Git proxy and sends `Pushed`.
6. The broker opens the pull request through the forge. The person merges (on the fake forge,
   from the website; on GitHub, on github.com).

Every step is in the audit log. Each flow, step by step, is in [flows/](flows/README.md).

## Crates

| Crate | Path | What it is |
|---|---|---|
| `muster-proto` | `crates/proto` | Wire types for the worker WebSocket and the browser API, IDs and errors. No I/O and no clock. Generates the web UI's TypeScript types (ts-rs) into `web/src/gen/` |
| `muster-broker` | `crates/broker` | The website: API, relay, registry, state, SQLite, audit, policy, communicator, vault and leases, forge (GitHub App and fake), the embedded web UI |
| `muster-git-proxy` | `crates/git-proxy` | The smart-HTTP Git proxy with the ref policy and the pack scan. Separate because it is security-critical and fuzzed |
| `muster-worker` | `crates/worker` | The worker process: identity, connection, sessions in a pty, hooks, peer tools, Git, the tab, attach |
| `muster` | `crates/muster` | The one binary: `broker`, `worker`, `attach`, `doctor`, `hook`, `mcp` |
| `xtask` | `xtask` | Repo tasks: `build`, `app`, `e2e`, `check-boundaries` |
| `muster-app` | `app` | The Tauri shell. Its own workspace, outside the main one |

`web/` is the React SPA ([web](web/README.md)). `cargo xtask check-boundaries` enforces the rules
on the dependency graph: `proto` reaches no network or clock crate, only `broker` and
`git-proxy` may hold GitHub credentials, `worker` reaches neither of them, and every crate is
reachable from `muster` ([ci_cd](ci_cd/README.md)).

```mermaid
flowchart TD
  muster --> broker[muster-broker]
  muster --> worker[muster-worker]
  muster --> proto
  broker --> gitproxy[muster-git-proxy]
  broker --> proto[muster-proto]
  worker --> proto
  app[muster-app] -. "runs as a sidecar" .-> muster
```

## The spec's crate plan, and where each part is now

The spec's "Rust: workspace layout and rules" plans about 25 crates. The first build keeps five
(ADR-025) and names modules after the plan, so a module can be split back out when a feature
needs it.

| Planned crate | Now | Notes |
|---|---|---|
| proto | `crates/proto` | As planned |
| broker-core | `broker::state`, `broker::registry`, `broker::policy` | No scheduler or label routing: the communicator picks the worker |
| broker-web | `broker::api`, `broker::web`, `broker::setup` | No passkeys |
| broker-vault | `broker::vault`, `broker::lease` | Stage 2 lease tested against a fake upstream only |
| policy-gate | `broker::policy` | Plain Rust rules with rule ids, no Cedar |
| audit | `broker::audit` | No checkpoints, anchoring or audit-verify yet |
| muster-session | `broker::registry` and `worker::conn` | WebSocket over localhost; no QUIC and no fallback (CLAUDE.md) |
| muster-ca | `worker::identity` and pairing in `broker::registry` | ed25519 keys and a confirmed code; no certificates |
| forge, forge-github, fake-forge | `broker::forge`, `forge/github.rs`, `forge/fake.rs`; `git_proxy::FakeUpstream` | The GitHub App is untested against GitHub |
| git-proxy | `crates/git-proxy` | As planned |
| git-ops | `worker::git` | Calls the `git` CLI |
| git-credential | Not built | The per-task secret sits in the remote URL instead |
| cas, manifest | Not built | Storage beyond a worker's own area is out for now |
| term-relay | Session screens in `broker::relay`, `worker::tab`, `worker::attach` | No remote shell (F-7) |
| worker-core | `worker::session`, `worker::events`, `worker::hook`, `worker::lease` | No Clock or Transport trait yet: time comes from a plain `now_ms()` |
| agent-sandbox | Not built | No sandbox in the first build (CLAUDE.md) |
| worker-daemon, worker-cli | `worker::lib`, `crates/muster` | |
| worker-tray | `app/` | One app for the broker and its worker, not a tray per worker |
| svc-install, updater | Not built | |
| simtest, telemetry | Not built | Tests use fake agents and a fake forge; logs go through `tracing` |

## Not built, on purpose

The spec's "Out for now" list: QUIC and the TCP 443 fallback, Linux and Windows, the shared storage
layer, full sandbox hardening, several people, a cloud broker, a web IDE, agents other than Claude
and Codex. Also not built: the remote terminal (F-7) and sleep handling beyond pausing a task by
hand (F-6). What works and what was only checked with fakes is in
[`docs/projects/alpha-local/status.md`](../projects/alpha-local/status.md).

## Where to go next

| To understand | Read |
|---|---|
| The API routes, frames and on-disk layout in detail | [contract.md](contract.md) |
| One component | [broker](broker/README.md), [worker](worker/README.md), [git-proxy](git-proxy/README.md), [proto](proto/README.md), [web](web/README.md), [app](app/README.md) |
| One flow end to end | [flows/](flows/README.md) |
| Checks, tests and the end-to-end run | [ci_cd/](ci_cd/README.md) |
| Running against real GitHub | [setup.md](setup.md) |
| Why a choice was made | [`docs/product/adr/`](../product/adr/README.md) |
