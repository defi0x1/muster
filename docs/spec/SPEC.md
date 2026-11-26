# Specification

## How to read this document
- Order of authority: the Decisions table, then the Prototype tab (behavior and layout), then Team notes. The Mesh, Features, Roadmap, Landscape and Borrowed ideas tabs are research and options. They do not bind the build.
- If two places disagree, the higher one wins and the other should be fixed. The Features tab has 38 MVP items and is not reconciled with the prototype yet.
- Status words: Decided, Recommended, Open. Only Decided is settled.
- Words: use the words in the vocabulary table. Do not show internal names.

## Product in one page
- Problem: a developer works on several machines, each with its own environment and tools. Agent tools run on one machine and drive one vendor. The person is the glue between the machines.
- Solution: one website where the person signs in once to GitHub, Claude and Codex, adds their own machines, and chats with a communicator worker. It splits the work, gives each task to a suitable machine, and talks to the sessions on the other workers.
- Result: every task comes back as a pull request on one repository. Large files go to separate storage. The website only relays, keeps the vault, checks policy and records the audit log.
- Scope now: one person, one GitHub repository, a handful of their own machines.
- Out for now: teams and sharing, other Git hosts, billing and pricing, a web IDE, other people's machines.

## Decisions
| Decision | Status | Note |
|---|---|---|
| Personal use first: one person, one repository, chat is the main way to work | Decided | From the team. The enterprise-first framing in the original brief no longer applies. |
| The broker (the website) is plumbing, not a language model | Decided | It relays, keeps the vault, checks policy and records the audit log. |
| The person chats with the communicator, a Claude or Codex session run by the broker | Decided | It is part of the broker side: an agent session on the built-in worker next to the website. The broker itself stays plumbing. The communicator talks to the sessions on the person's machines through the broker. |
| The person talks to one worker or one session by typing @name in the chat | Decided | The communicator relays the message. See flow F-4. |
| A worker is a machine that can run many sessions (Claude, Codex, other code) | Decided | A worker needs no login of its own. |
| The person signs in to GitHub, Claude and Codex once on the website. The broker keeps them in an encrypted vault and lends a short lease per task | Decided | The GitHub App key and the provider sessions are the broker's most sensitive data. |
| GitHub is connected as a GitHub App with short-lived installation tokens, one repository | Decided | Avoids GitHub's limit of 10 OAuth tokens per user and app, because installation tokens are not tied to a user. |
| Git is how work comes back: one branch per task, one pull request per task, agents never push to main | Decided | Team must-have. |
| Large files live in storage that never overlaps Git | Decided | Team must-have. |
| Machines connect outward to the website, with no inbound ports and no SSH | Recommended | Relay now, direct connection later. The original brief proposes QUIC with mutual TLS and a TCP 443 fallback. |
| Machines are enrolled like GitHub runners: one-time token, key pair made on the machine, short-lived mutual-TLS certificate | Recommended | From the original brief and the team notes. |
| Machines have capability labels (OS, tools, network zone) and tasks are routed by label | Recommended | From the original brief. |
| Agent-to-agent calls go through the broker, read-only by default, with an allowlist and approvals | Recommended | From the original brief. |
| The broker does not keep the content of conversations | Recommended | Option B on the Design options tab. Content stays on the machine. |
| Native agent drivers first, Zed ACP as an adapter, skip the IBM ACP | Recommended | Pending team confirmation. |
| How a machine uses a lease: a short-lived credential, or a local proxy so it never sees the token | Open | Needs a technical spike: how Claude Code and Codex use and refresh sessions, and whether two machines can use one account at once. |
| Agents can see each other by default, or only when allowed | Open | Team question. The prototype defaults to only when allowed. |
| A sleeping machine pauses its tasks, or its tasks are re-queued after a time limit | Open | The original brief says re-queue. The prototype pauses. |
| The chat agent chooses the machine for a task, with an override | Open | The prototype assumes automatic, shown with its reason. |
| Windows machines: WSL2 or native | Open | Research disagreed. WSL2 is sandboxed. Native is unconfined. |
| Who hosts the broker: a service, or each person's own server | Open | Team question. |
| Storage is per project or global, and the retention rule | Open | Team question. The prototype offers 30, 90 days or forever. |
| The communicator is called communicator | Decided | The user chose this name. Never orchestrator. |
| Backend and web UI live in one repository; the web UI is one TypeScript SPA (Vite + React) | Decided | The owner chose this on 2026-11-27. See ADR-012. |
| GitHub only, so the word is pull request | Open | The team said merge request. |

## System parts
The website is the broker. The communicator is an agent session the broker hosts, not broker code.
| Where | Part | What it does |
|---|---|---|
| Website (broker) | Relay | Carries chat, session streams, terminal and agent messages between the browser and the workers. Passes content through without storing it. |
| Website (broker) | Registry and router | Knows each machine, its labels, health and free slots. Picks a machine for a task from the labels it needs. |
| Website (broker) | Vault | Keeps the GitHub App key and the Claude and Codex sessions encrypted. Issues a lease per task and revokes it. |
| Website (broker) | Policy and audit | Checks every agent-to-agent call against the rules. Writes an append-only log. |
| Website (broker) | Git proxy | Mints a short-lived, repository-scoped GitHub token for each task. |
| Website (broker) | Storage | An object store for large files, content-addressed, linked by ID from tasks and pull requests. |
| Communicator session | Communicator | A Claude or Codex session hosted by the broker. The agent the person chats with. Splits a request into tasks, asks workers questions, relays @messages, answers from AGENTS.md. |
| Worker (each machine) | Daemon | Holds the outbound connection, reports labels and load, starts and stops sessions, runs local proxies. |
| Worker (each machine) | Session | One agent run (Claude Code, Codex, other) in its own worktree, with its own ports and limits, using one lease. |
| Worker (each machine) | Terminal | A real shell for the person, opened through the relay. Off by default, needs a passkey. |
| Worker (each machine) | Machine app | Menu bar or tray window and a command line showing status, settings and the install terminal. |

## Data model
Proposed. Names and fields can change when the build starts.
| Thing | Fields | Notes |
|---|---|---|
| Account | provider (github, claude, codex), owner, status, plan, refreshed at | Stored in the vault. One per provider for a person. |
| Machine | id, name, os, labels, slots, connection (direct or relay), state, last seen, certificate expiry, hosts the communicator | State is one of working, ready, asleep, offline. |
| Task | id, title, goal, machine, needs (labels), agent, owned paths, read-only paths, acceptance command, budget, status, cost, branch, pull request, blocked by | One task has one session. |
| Session | id, task, machine, account, worktree, started at, last event | The unit that holds a lease. |
| Lease | id, session, account, machine, issued at, expires at, revoked at | Short (15 minutes in the prototype), renewed while the task runs, kept in memory on the machine. |
| Message | id, from, to, task or chat, text, state (delivered, queued) | Covers chat, @messages, worker questions and answers. |
| Approval | id, task, action, command, state (open, approved, denied), decided by, decided at | Created when an agent wants something the policy does not allow. |
| Branch and pull request | branch, base, commits, pull request number, state, checks | Created by the task, merged by the person. |
| Artifact | content id, size, task, path, stored at | A large file saved once, linked by ID. Never in Git. |
| Policy rule | scope (peer calls, terminal, writes), effect (allow, ask, deny), labels | Defaults: peer calls read-only, writes in a labelled zone ask first. |
| Audit event | time, actor, action, target, route (kept, passes through, direct) | Append-only. Content that passes through is not stored. |

## F-1 Onboarding
1. The person signs up with a passkey.
2. The website shows an install command with a one-time code. The person runs it in a terminal on the first machine.
3. The machine generates a key pair, connects out, and shows the same code. The person confirms it on the website.
4. The broker issues a short-lived certificate, the machine reports its labels and the setup check runs.
5. The person connects GitHub (one repository), then signs in to Claude and Codex. Continue needs GitHub and at least one agent.
6. The first check task runs on the first machine and the Home screen opens.

## F-2 Task dispatch
1. The person asks the communicator for something.
2. The communicator proposes a plan: tasks that change different files, each with the labels it needs and the machine it chose, with the reason.
3. The person approves. For each task the broker issues a Git token and a vault lease, and the machine starts a session in a new worktree on a branch mesh/<task>.
4. The session streams its steps to the website, which relays them to the browser.
5. When the check passes, the machine pushes the branch and a pull request opens. The task shows Ready to review.

## F-3 Approval
1. A session asks for something the policy does not allow, such as installing a dependency.
2. The broker creates an approval and shows it under Needs you on Home and on the phone. The task waits.
3. The person approves or denies. The session continues or takes the other route.

## F-4 Talking to a worker or a session with @
1. In the chat the person types @ and a list of workers and sessions appears. Tab completes the first match.
2. Sending @office-pc what are you working on? makes the communicator relay the text to that worker. @t-101 and a note steers that session.
3. If the target is asleep, the message is queued and delivered when it wakes.
4. The worker replies in the chat under its own name. The exchange appears in the agent message list and in the audit log.

## F-5 Lease lifecycle
1. A session starts. The broker issues a lease for the account the agent needs.
2. The machine keeps the lease in memory only. The broker renews it while the task runs.
3. The task ends, the machine is removed, or the person disconnects the account. The broker revokes the lease.

## F-6 Sleep and wake
1. A machine closes its lid. The connection drops and the machine shows Asleep.
2. Its sessions pause. The state, not the content, stays visible on the website.
3. When the machine wakes it reconnects, resumes the sessions and delivers queued messages.

## F-7 Remote terminal
1. The person turns on remote access for a machine. It asks for a passkey and lasts 15 minutes.
2. The machine opens a shell. Keystrokes and output travel through the relay. The session is recorded in the audit log.

## Requirements, as Given / When / Then
| ID | Given | When | Then | Screen |
|---|---|---|---|---|
| R-01 | Signed in, no machine | The person adds a machine | They get one command with a code. After they confirm the same code on both sides, the machine is trusted and checked. | S-02, W-01 |
| R-02 | The code has expired or a firewall blocks the machine | Pairing fails | The screen names the cause and one fix. Nothing was trusted. | S-02 |
| R-03 | A machine is added, no accounts yet | The person opens Connect | GitHub, Claude and Codex each show their state. Continue stays off until GitHub and one agent are connected. | S-03 |
| R-04 | A plan with two tasks that touch different files | The person approves | Each task starts on the chosen machine on its own branch, and they run at the same time. | S-04, S-06 |
| R-05 | A task needs permission | It asks | It appears under Needs you on Home and on the phone, and the task waits for the person. | S-04 |
| R-06 | Tests pass on a task | The agent finishes | A pull request opens and the task shows Ready. Merging is the person's action. | S-06 |
| R-07 | A machine closes its lid | The connection ends | The machine shows Asleep, its tasks pause and resume when it wakes. Nothing is reported as failed. | S-08 |
| R-08 | Remote terminal is off by default | The person turns it on from the website | It asks for a passkey, records the session, and expires after 15 minutes. | S-09, W-03 |
| R-09 | A task makes large files | It finishes | The files are saved outside Git under the task and listed under Files. | S-06, S-07 |
| R-10 | The chat is open | The person types @ then a worker name and a message | The message reaches that worker and its reply appears under its name. A sleeping worker queues the message. | S-13 |
| R-11 | A task is running | The person types @ then the task id and a note | The note is added to that session and the agent acknowledges it. | S-13, S-06 |
| R-12 | An account is connected | A session starts | The machine holds a lease for that account, shown under Connections. It is revoked when the task ends. | S-10 |
| R-13 | Two workers talk to each other | A call is made | The policy is applied, the call is relayed and one audit line is written. Reads are allowed, writes in a labelled zone ask first. | S-10 |
| R-14 | A task needs labels | The communicator picks a machine | It chooses a machine that has the labels and says why. The person can override. | S-04, S-06 |

## Keyboard and chat
| Feature | How | What it does |
|---|---|---|
| Command palette | Cmd or Ctrl and K | Go to a page, open a task or machine, add a machine, switch theme. |
| Go to | g then h, t, m or s | Home, Machines, Settings. The communicator chat and the tasks live on Home. |
| Mention | @ in the chat box, Tab to complete, Enter to send | Workers and sessions, with their state. |
| Approve | Buttons on the Needs you row | The same actions on the phone. |

## Screen inventory
Generated from the prototype's Screen map. Each screen also has its states in the prototype.
| ID | Side | Screen or state | What it shows |
|---|---|---|---|
| S-01 | Website | Landing and sign-up | The first page. Sign up with a passkey. |
| S-02 | Website | Add a machine: waiting for the computer | The command with its code, and what the computer will do. |
| S-02 | Website | Add a machine: confirm the code | The computer found the website. You confirm both sides show the same code. |
| S-02 | Website | Add a machine: setup check | Checks tick while the machine finishes. |
| S-02 | Website | Add a machine: paired and trusted | Success, with the choice to keep it available after a restart. |
| S-02 | Website | Add a machine: blocked by a firewall | What failed, why, one fix, and a way to copy details for IT. |
| S-02 | Website | Add a machine: code expired | A new code is one click away. Nothing was installed. |
| S-03 | Website | Connect your accounts | GitHub on one repository, then Claude and Codex, signed in once. |
| S-03 | Website | Accounts connected, ready to continue | All three connected. Continue opens the app. |
| S-04 | Website | Home: first time, no machine | An empty state with one action. |
| S-04 | Website | Home: nothing needs you | The chat with a calm summary line. |
| S-04 | Website | Home: something needs you | Approvals appear on top with Approve and Deny on the row. |
| S-05 | Website | Tasks | One list, grouped by what needs you. |
| S-06 | Website | Task: conversation | What the agent did, questions it asked, pause, steer, stop. |
| S-06 | Website | Task: changes | Pull request, changed files, and the history graph. |
| S-06 | Website | Task: files | Large files the task produced. |
| S-06 | Website | Task: details | What the task may do, its check, and activity details. |
| S-06 | Website | Task: failed | The state a task shows when it cannot finish. |
| S-07 | Website | All files | Large files across tasks, kept apart from Git. |
| S-08 | Website | Machines | Cards with state, connection, tasks, and the last 24 hours. |
| S-08 | Website | Machines: one asleep | Asleep is neutral and says what will resume. |
| S-09 | Website | Machine: overview | State, connection, protection, logins, tasks. |
| S-09 | Website | Machine: remote access | Off by default. Turning it on asks for a passkey. |
| S-09 | Website | Machine: activity | What this machine and the website exchanged, in plain words. |
| S-10 | Website | Settings: connections | GitHub, Claude and Codex accounts, the vault, and active leases. |
| S-10 | Website | Settings: policy | Agent-to-agent calls, what they may do, remote terminal rules. |
| S-10 | Website | Settings: storage | Where large files go and how long they are kept. |
| S-10 | Website | Settings: audit log | Every task, message, lease and terminal session. |
| S-10 | Website | Settings: account | Sign-in, where the communicator runs, privacy, notifications. |
| S-11 | Website | Settings: advanced | How it connects, activity details, and the two-sided layout. |
| W-01 | Machine app | Install terminal | What you see on the computer while it pairs. |
| W-02 | Machine app | Status | Connection, tasks, load, protection, logins. |
| W-03 | Machine app | Settings | Stay awake, start at login, remote access toggle, updates. |
| W-04 | Machine app | Command line | The same status as text. |
| S-06 | Website | Task: waiting for another task | Queued because another task owns the same files. |
| S-06 | Website | Task: paused | Paused by you, with Resume. |
| S-06 | Website | Task: stopped | Stopped by you. The branch keeps what was done. |
| S-12 | Website | Git history | Branches and history of the repository: main, one branch per task, pull requests, merges. |
| W-05 | Machine app | Asleep | What the app shows when the lid is closed. |

## What the prototype proves
| Part | Status | Meaning |
|---|---|---|
| Screens, wording, states and their order | Real | Build it as shown. |
| Account sign-in, leases, task rules, approvals, the order of steps, @messages | Simulated | Behavior is scripted. The rules are proposals to build against. |
| Driving agents, leases, resuming after sleep, the sandbox, the relay, passkeys, GitHub, storage | Not proven | Need the spikes below before the build is promised. |
| Numbers, names, costs, timings | Illustrative | Example data. |

## Rust: crate choices
Use = take it as is. Wrap = use it behind a thin layer of ours. Build = write our own.
| Need | Pick | Verdict | Note |
|---|---|---|---|
| Tunnel transport | quinn 0.11 | Use | QUIC. Use raw streams with a custom ALPN. HTTP/3 crates (h3 0.0.8) are pre-0.1, so skip them. |
| Tunnel with TCP 443 fallback | yamux 0.14 + tokio-tungstenite + rustls | Build | No crate puts QUIC and a TCP/WebSocket fallback behind one session type. See mesh-session below. |
| TLS | rustls 0.23.x | Use | Stay on 0.23. rustls-platform-verifier needs a thin wrapper: it may read the OS trust store only once. |
| Certificate authority | rcgen 0.14 + x509-parser 0.18 | Build | No Rust step-ca. One-time token, CSR, short-lived certificates, per-worker revocation. |
| Passkeys | webauthn-rs 0.6 | Use |  |
| Web server, API | axum 0.8, tower, hyper 1 | Use |  |
| Web UI | One TypeScript SPA: Vite + React, TanStack Router and Query, xterm.js for the terminal, React Flow for the mesh graph | Use | Replaces htmx + askama (ADR-012). Types generated from proto with ts-rs. Live updates over SSE, terminal over WebSocket. Built files are embedded in broker-web. Avoid Leptos, Dioxus and Yew for v1. |
| GitHub | octocrab 0.54 behind our own forge trait | Wrap | Add a rate budget, a token cache and merge-queue calls. 1-hour tokens, up to 500 repos each. |
| Git on the machine | system git CLI + gix 0.91 for reads | Wrap | Treat gix push and sparse checkout as unproven until the spike. |
| Large files | object_store 0.14, fastcdc 5, blake3 | Wrap | Chunking and storage exist. The manifest, pointer files and garbage collection do not. |
| Database | sqlx 0.9 on SQLite, Litestream sidecar | Use | Keep the schema Postgres-compatible with tenant_id everywhere. Avoid sled. |
| Vault | RustCrypto XChaCha20-Poly1305, hkdf, argon2, hpke | Build | No crate has leases, renewal, revocation or restart survival. KMS or HSM backends are optional. |
| Secrets in memory | zeroize, secrecy, region | Wrap | One SecretBuf type, modelled on the codex-rs process-hardening crate. |
| Policy | cedar-policy 4.15 | Wrap | Default deny. Cedar has no approvals, so add a policy-gate. |
| Audit log | ct-merkle 0.3 (optional), ed25519 | Build | Hash chain, signed checkpoints, external anchor, audit-verify tool. |
| Sandbox | fork of codex-rs sandboxing crates (Apache-2.0) | Build | Seatbelt, bwrap + landlock + seccomp, Windows token and WFP, domain-allowlist proxy. Windows is the largest part. |
| Service install, tray, updates | service-manager, windows-service, tauri 2, cargo-dist | Wrap | cross is stale. Use native CI runners, cargo-zigbuild and cargo-xwin. |
| Agent protocol (ACP) | agent-client-protocol 5.6 (official) | Wrap | Protocol v1 is stable. It has no credentials, limits or worktree story. Adapters exist for Claude Code and Codex. |
| Peer tools (MCP) | rmcp 3.x | Wrap | Check the license line in Cargo.toml first. A per-session MCP server with token-derived identity is ours to write. |
| Drive Claude Code | claude-codes (tracks the CLI version) behind our own loop | Wrap | No official Rust SDK. Run the CLI as a subprocess. Avoid claude-agent-sdk: its repository returns 404. |
| Drive Codex | codex app-server over stdio (JSON-RPC) | Wrap | Generate types from its schema. The Codex Rust crates are not on crates.io: use a pinned git dependency or the binaries. |
| Credential proxy on the machine | hyper 1.13 | Build | Loopback proxy that adds the real credential. All three agents accept a base-URL override. |
| Process tree | process-wrap 11 + nix + win32job | Use | command-group is stale. |
| Terminal on the machine | portable-pty 0.9 + vt100 0.18; xterm.js on the web | Wrap | Streaming, resize and replay are ours. |
| Git worktrees | system git CLI + a small WorktreeManager | Use | gix cannot yet checkout, merge or push. |
| Observability, tests | tracing, OpenTelemetry, turmoil, shuttle | Use | Pin all OpenTelemetry crates together. |

## Rust: tools we write, riskiest first
| # | Tool | What it does | Size | Why it ranks here |
|---|---|---|---|---|
| 1 | broker-vault | Encrypted store with leases, renewal, revocation, restart survival. | 3-5k lines | A compromised broker reaches every unsealed secret. |
| 2 | mesh-session | One session type over QUIC with a TCP 443 / WebSocket fallback, priority so the terminal is not starved by file transfer. | large | Blocks F-1, F-7 and sleep resume. |
| 3 | agent-sandbox + egress proxy | Per-OS sandbox by forking the codex-rs crates. | large (Windows most) | Only barrier between an agent and the person's files. |
| 4 | git-proxy | Smart-HTTP proxy so a worker never holds a token. Ref policy, token injection, audit. | 2-3k lines | Protocol risk and security risk. |
| 5 | cas + manifest | Content-addressed store, Git pointer files, garbage collection, no overlap with Git. | 4-6k lines | Data-integrity risk. |
| 6 | mesh-ca | Enrollment token, CSR, short-lived certificates, revocation checked at handshake. | medium | Identity of every worker. |
| 7 | policy-gate | Allow, Deny, NeedsApproval on top of Cedar. Approval bound to session, command hash and expiry. | about 2k lines | Broker-held. A worker never reports its own labels. |
| 8 | audit log + audit-verify | Hash chain, Ed25519-signed Merkle checkpoints, external anchor. | about 2k lines | Without an anchor the broker can rewrite its own log. |
| 9 | simtest | Fake clock and transport, with a sleep/wake fault that kills sockets silently. | 1-1.5k lines | Makes every resume claim testable. |
| 10 | forge-github | Webhooks with dedupe, token cache, rate budget, merge queue. | 3-4k lines | No Rust probot-like layer exists. |
| 1b | lease manager + per-agent injectors | Gives each agent a short lease in the form that agent accepts: Codex has a host-supplied token mode and an in-memory credential store, Claude reads a file, the Keychain or an environment variable. | large | This is the open question SP-1. The mechanism is not chosen yet. |
| 3b | credential proxy | Loopback proxy that injects the real credential so the agent never holds it. | 1-1.8k lines | Candidate answer to SP-1. |
| 11b | event normaliser, permission broker, peer-tools MCP server, worktree manager, driver contract tests | Turn each agent's events and permission prompts into one shape and test every driver against it. | 1-2k lines each | Keeps Claude, Codex and later agents interchangeable. |
| 11 | mesh-wake, updater, eventlog, term-relay, svc-install, SecretBuf | Smaller tools. | 0.5-2k lines each | Updater can brick machines: sign and roll back. |

## Rust: workspace layout and rules
```
Cargo.toml                workspace, shared dependency versions
crates/
  proto/                wire types, IDs, errors. No I/O.
  broker-core/          scheduler, task states, worker registry, policy. Pure logic.
  broker-web/           axum: JSON API, SSE, WebSocket, passkeys; serves the embedded SPA
  broker-vault/         vault and leases
  policy-gate/          Cedar plus approvals
  audit/                log, checkpoints, audit-verify
  mesh-session/         QUIC + fallback session
  mesh-ca/              enrollment and certificates
  forge/  forge-github/ forge trait and the GitHub App
  git-proxy/  git-ops/  git-credential/
  cas/  manifest/       large-file store, kept apart from Git
  term-relay/           terminal over the tunnel
  worker-core/          runs sessions, sandbox, Clock and Transport traits
  agent-sandbox/        per-OS sandbox
  worker-daemon/  worker-tray/  worker-cli/  svc-install/  updater/
  simtest/  fake-forge/  telemetry/  xtask/
web/                    TypeScript SPA (Vite + React, pnpm), built into broker-web
```
- Rule: proto, broker-core, worker-core, cas and manifest never touch the network or the clock directly. Traits are injected so simtest can run them.
- Rule: only forge-github and git-proxy hold GitHub credentials. Workers never depend on them.
- Confidence: versions and dates were read from crates.io. Maturity, size estimates and most design claims are the researchers' judgment and are not tested. Audits, CVEs and RustSec advisories were not checked. Run cargo-deny and cargo-audit before depending on any crate.
- Spikes first: a TLS-inspecting proxy against the three fallback modes, QUIC against WebSocket on networks that block UDP, sleep and wake on all three systems, gix push and sparse checkout, merge-queue API coverage in octocrab, and signing and notarization on macOS and Windows.

## Technical spikes before the build
| ID | Topic | Question | Why it matters |
|---|---|---|---|
| SP-1 | Lease mechanism | How Claude Code and Codex read and refresh their sessions. Whether a local proxy can inject the credential. Whether two machines can use one account at once. | Decides the vault design. Blocks F-5. |
| SP-1b | Lease experiments | Run these: memory-only injection, revoking a lease mid-stream, two machines refreshing the same login at once, and the loopback proxy against each agent. About 20 experiments are listed in the research notes. | Chooses between a short-lived credential and the proxy. |
| SP-2 | Worker driving an agent | Start an agent on a machine, stream its steps, stop it, and run several sessions at once. | Blocks F-2. |
| SP-3 | Pause and resume | What survives a lid close: the agent process, the session, the connection. | Decides pause versus re-queue. |
| SP-4 | Relay and enrollment | Outbound connection with the fallback, one-time token, certificate, revocation. | Blocks F-1 and F-7. |
| SP-5 | Sandbox on a personal machine | What WSL2, the macOS sandbox and Linux give, and what native Windows gives up. | Decides the Windows default. |

## Vocabulary
| Show the person | Instead of |
|---|---|
| Machine or worker | runner, node |
| Task | job |
| Pull request | merge request (GitHub only) |
| Needs you, Failed, Working, Ready, Asleep, Offline | any other status word. Always an icon and a word. |
| Activity details, Audit log | wire log, events |
| Connected directly, via the website | peer to peer, relay |

## Changelog
| Date | Change |
|---|---|
| 2026-11-27 | Web UI is one TypeScript SPA (Vite + React) in web/ of the same repository, replacing htmx + askama. broker-web serves JSON, SSE and WebSocket and embeds the built SPA. See ADR-012. |
| 2026-11-26 | Home is the workbench: the mesh graph and the task list on the left, and a side panel on the right that shows the communicator chat, or the selected task (conversation, changes, files, details), Git history or all files. Tasks is no longer a tab. No separate Communicator tab: the chat is on Home, with the mesh graph above it and the ask bar docked at the bottom. Added a Live tab: a seeded mesh with four workers (code, review, plan, test) that keeps moving. Communicator is now a Claude or Codex session hosted by the broker. Home shows a live graph of you, the communicator, the broker, the machines with their sessions, GitHub and storage. Added the Connect step, the vault, leases, labels, policy, storage and audit log. Chat is with a communicator worker. Added @mention. Expanded this tab with the system parts, data model, flows and spikes. |
