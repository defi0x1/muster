# Broker

The broker is the crate `muster-broker` (`crates/broker/`). It is the website: one axum server
that serves the web UI, the browser API, the worker WebSocket, the Git proxy and the credential
proxy, and that hosts the communicator. It relays, keeps state, checks policy, writes the audit
log and talks to the forge. It is plumbing and never a language model (ADR-002): the
communicator is a `claude` process the broker starts per chat turn, not broker code. For the
whole system read [`../architecture.md`](../architecture.md); for the API table and wire rules,
[`../contract.md`](../contract.md). This file is the inside of the crate, as the code is now.

## Where it runs

`muster broker` (`crates/muster/src/main.rs`, function `broker`) builds a `Config` and calls
`Broker::open`, then `Broker::serve`. It always binds `127.0.0.1`, port `--port` (default 7777);
no flag picks another address. The data folder is `--data`, default `~/.muster/broker/`. The
forge is the fake forge by default (`--fake-forge [REPO]`) or the GitHub App (`--github`). The
vault key is in the macOS Keychain, or in `<data>/vault.key` with `--vault-key-file`.

### The data folder

| Path under `<data>/` | Written by | What it is |
|---|---|---|
| `broker.lock` | `main.rs` `lock_data` | Exclusive file lock, one broker per data folder. Holds the port. |
| `broker.db` (plus `-wal`, `-shm`) | `db.rs` | SQLite in WAL mode, one table of JSON records. |
| `audit.log` | `audit.rs` | Append-only, hash-chained audit lines. |
| `vault.json` | `vault.rs` | The Claude token sealed with XChaCha20-Poly1305, mode 0600. |
| `vault.key` | `vault.rs` | The 32-byte vault key in hex, mode 0600. Only with the file key. |
| `git-tmp/` | `lib.rs` | Spool for pushes and pack checks. Wiped on every start. |
| `fake-forge/repo.git`, `fake-forge/next-pull` | `forge/fake.rs` | The fake forge's bare repository and its next pull request number. |
| `github-app.json`, `github-app.pem` | `setup.rs` | GitHub App settings and private key, mode 0600. |
| `github-installation.json` | `forge/github.rs` | The installation and the one repository chosen at sign-in. |
| `communicator/` | `communicator.rs` | Empty working folder for the communicator's `claude`. |
| `communicator-mcp.json` | `communicator.rs` | MCP config with the communicator's bearer token, mode 0600. |

### Startup and shutdown

1. `main.rs` creates the data folder and takes `broker.lock` with `try_lock`; a second broker
   on it stops with "Muster is already running on <port>". It picks the vault key, the forge
   and a `ClaudeCommunicator`.
2. `Broker::open` (`lib.rs`) opens SQLite, opens the audit log and checks it against the stored
   head, loads `State`, wipes `git-tmp/`, opens the vault, makes a random communicator token and
   builds the Git proxy (with a weak reference back to the broker).
3. `main.rs` binds the listener and writes the port into `broker.lock`.
4. `Broker::serve` stores the port, tells the forge its base URL, starts `refresh_git` (every
   60 s) and `watch_vault` (every hour), and runs `axum::serve` with `api::router`.
5. Ctrl-C or SIGTERM (`shutdown_signal`) ends it gracefully: the loops are aborted and
   `Audit::flush` waits until every record is on disk.

No communicator process runs at start; the first chat line starts the first turn.

## Module map

| Module | File | What it does |
|---|---|---|
| crate root | `src/lib.rs` | `Config`, `Broker` (a cheap `Arc<Shared>` clone), `open`, `serve`, helpers `record`, `save`, `live`, `post_message`, the vault watch. |
| `api` | `src/api.rs` | The router, Host and CSRF checks, caller from cookie or bearer, every `/api` handler, plan checks, task stop, retry, pause, merge. |
| `relay` | `src/relay.rs` | `handle_frame` for worker frames, session binding, `start_queued`, `deliver` and the offline queue, peer calls, the screen WebSocket. |
| `registry` | `src/registry.rs` | WS `/worker`: handshake, pairing, binding a connection, disconnect. |
| `state` | `src/state.rs` | `State` behind one mutex, `State::load`, name resolution, path rules. |
| `db` | `src/db.rs` | `Db`: SQLite pool, `put`, `delete`, `all` over the `records` table. |
| `audit` | `src/audit.rs` | `Audit`: the writer task, group commit, chain check, recent events in memory. |
| `policy` | `src/policy.rs` | `policy::api` and `policy::peer`: plain Rust rules that return a rule id. |
| `communicator` | `src/communicator.rs` | `Communicator` trait, `StubCommunicator`, `ClaudeCommunicator` (one `claude -p` per turn). |
| `mcp` | `src/mcp.rs` | `muster mcp --communicator`: the stdio MCP server with four tools. |
| `lease` | `src/lease.rs` | Lease bearers and the credential proxy at `/lease/anthropic`. |
| `vault` | `src/vault.rs` | The sealed Claude token and its key (Keychain or file). |
| `git` | `src/git.rs` | Git proxy wiring: secret to `Binding`, push audit, credential refresh. |
| `forge` | `src/forge.rs` | `Forge` trait, `StubForge`, `Upstream`, `Merged`. |
| `forge::fake` | `src/forge/fake.rs` | `FakeForge`: bare repository served by `git http-backend`. |
| `forge::github` | `src/forge/github.rs` | `GitHubForge`: App JWT, installation tokens, OAuth sign-in, pull requests. |
| `setup` | `src/setup.rs` | `/setup/github`: create the GitHub App from a manifest. |
| `web` | `src/web.rs` | The SPA from `web/dist`, embedded at build time. |

```mermaid
flowchart LR
  Browser -->|"/api, SSE, screen WS"| API[api.rs]
  Worker -->|"WS /worker"| Reg[registry.rs]
  Reg -->|frames| Relay[relay.rs]
  API & Relay --> Policy[policy.rs]
  API --> Relay
  API & Relay & Reg --> State[(state.rs mutex)]
  API & Relay & Reg -->|save| Db[(db.rs SQLite)]
  API & Relay & Reg -->|record| Audit[audit.rs writer]
  Relay -->|hear, note| Comm[communicator.rs]
  Comm -->|"claude -p"| MCP["mcp.rs (child)"]
  MCP -->|"bearer, /api/c/*"| API
  Relay -->|lease_for| Lease[lease.rs]
  Lease --> Vault[vault.rs]
  Git[git.rs + muster-git-proxy] -->|binding| State
  Git & Relay & API --> Forge[forge.rs]
```

## How it works

### In-memory state and the lock rule

`State` (`state.rs`) holds workers, live connections, pending pairings, tasks, sessions,
approvals, plans, the last 200 chat lines, the offline queue, Git secrets, sign-in cookies and
OAuth `state` nonces. It sits behind one `std::sync::Mutex`, reached through `Broker::state()`.
The rule: never hold the guard across an `.await`. Handlers change state, collect what to send
or save, drop the guard, then do the I/O. Changes go to browsers as `Live` events on a
`broadcast` channel (1024 deep) that GET `/api/live` streams as SSE; a browser that lags loses
the stream and reloads the snapshot.

### Persistence

`db.rs` has one table, `records(kind, id, body)`, with JSON bodies. Kinds: `worker`, `task`,
`secret`, `plan`, `approval`, `message`, `queued`, `communicator` (the conversation id) and
`audit` (the log head). Every change is written through with `Broker::save`; errors are logged,
not returned. `State::load` reads everything back at start: every worker is Offline, a Working or
Needs you task becomes Paused, and the secret of an ended task is deleted.

Memory only, lost on restart: sessions and their steps (last 500 per session), pending
pairings, sign-in cookies, leases and the "paused by the person" set.

### Registry and pairing

`registry::worker_ws` refuses an upgrade that carries a foreign Origin (a worker sends none) and
caps frames at `MAX_FRAME` (16 KiB). `handshake` reads `Hello`, sends a 32-byte `Challenge`,
checks the ed25519 `Proof` with `verify_strict`. Each step has a 30 s timeout. A known key gets
its stored worker id. An unknown key gets a `Pairing` with a code (`pairing_code`: blake3 of
nonce and key, first 8 bytes mod 1,000,000, shown `123-456`) and a fingerprint; the worker gets
`PairPending`, and the broker waits for the person, pinging every 10 s and giving up after 30 s
of silence. `PairingGuard` removes the pairing however the wait ends. `confirm_pairing` makes a
`w-` id and a unique name (`unique_worker_name`: never id-shaped, never taken) and stores the key.

`bind_connection` gives each connection a number, stores it in `conns`, unbinds the worker's old
sessions and sends `Welcome`. A newer connection replaces an older one. `unbind_connection`
pauses the worker's Working and Needs you tasks, marks it Offline, and schedules lease
revocation after 60 s if it is still gone.

### The relay

`Broker::handle_frame` (`relay.rs`) takes the worker id from the connection, never from the
frame. Every frame names a session, and it must be bound to this connection (`State::bound`).
Two exceptions: `SessionStarted` re-binds one of this worker's own unfinished sessions after a
reconnect, and `OwnSession` registers a new `s-` id that is not already an id or a name. Any
other frame is dropped and audited as `frame.dropped` with rule `session-binding`.

| Worker frame | What the broker does |
|---|---|
| `SessionStarted` | Bind, task to Working (unless paused by the person or ended), prepare Git, flush the queue. |
| `Event` | Append a step (memory, 500 kept), publish `Live::Step`. |
| `Screen` | Base64 bytes, at most 8 KiB, to the session's screen broadcast. |
| `PermissionAsk` | New `Approval`, session and task to Needs you. |
| `PermissionAnsweredInTab` | First answer wins; a late one is audited `approval.late_answer`. |
| `OwnSession`, `OwnedPaths` | A task of kind own session; paths checked like a plan's. |
| `Say` | A peer call: caller set by the broker, policy, audit, `deliver`. |
| `Pushed` | Open the pull request through the forge once; task to Ready. |
| `SessionEnded` | Session ends, leases revoked, Git secret ends, task to Failed, Stopped or Ready. |
| `AttachControl` | Take or release control from `muster attach`, audited. |

`start_queued` starts every Queued task whose worker is connected and whose owned paths do not
overlap a running task. It builds `StartSession` with the prompt (worker context, then the goal),
the task's Git URL, base `main`, owned paths and the lease. There is no slot limit.

`deliver` sends a `Deliver` to the session's live connection. If none, the message is marked
queued and stored as a `queued` record, then `flush_queue` sends it when a session of that worker
binds. A message to an online worker with no session and no work starts a short task "Message
from ..." that owns no paths. The screen WebSocket (`screen_ws`) asks the worker for a snapshot,
then streams bytes; it asks again on lag. Input passes only while the session is controlled and
the caller is the person.

### Policy and rule ids

`policy.rs` has two functions. `policy::api(caller, action)` allows the person everything except
the communicator tools, and allows the communicator only its tools under `/api/c/`.
`policy::peer()` always allows (ADR-021). Every decision has a rule id that goes into the audit
line. The ids in use: `person.signed-in`, `communicator.tools`, `communicator.tools-only`,
`communicator-tools.bearer-only`, `peer.own-workers-open`, `peer.unknown-target`,
`session-binding`, `host-check`, `auth.state`, `approval.first-answer-wins`, `task.ended`,
`signature`, `forge.token`, and the push rules `git.*` that `git.rs` `push_rule` maps from the
proxy's refusal text (`git.own-branch`, `git.no-tags`, `git.no-force-push`, `git.no-workflows`
and others).

### The audit log

`audit.rs` has one writer task that owns `audit.log`. `record` sends to a channel (4096 deep).
The writer closes a batch after 50 ms or 256 records, writes it, calls `sync_data` once, then
stores the head (seq and hash) in the database. Each line is an `AuditEvent` plus `prev` and
`hash = blake3(prev + "\n" + json(event))`. On open, `read_chain` checks every line, and the log
must reach the stored head with the same hash, or `Broker::open` fails (`AuditError::Truncated`).
The last 10,000 events stay in memory for GET `/api/audit`, which returns at most 500.

Recorded: sign-in, pairing, connect and disconnect, session start, bind and end, approvals,
plans, task stop, retry, pause, merge, pull requests, messages and peer calls (target and route,
not the text), lease issue and revoke, Git secret end and every push decision, vault store,
policy denials, refused Hosts and dropped frames. `record_now` is the non-blocking form for the
Git proxy's hook.

### The communicator

`ClaudeCommunicator` (`communicator.rs`) runs one turn at a time from a queue. A turn runs the
program in `Settings.program` (`claude`, or `MUSTER_COMMUNICATOR_CMD`) with
`-p --output-format stream-json --verbose`, `--session-id` the first time and `--resume` after,
`--setting-sources ""`, `--strict-mcp-config --mcp-config <data>/communicator-mcp.json`,
`--tools ""`, `--allowedTools` the four MCP tools, `--permission-mode dontAsk`,
`--max-turns 8` and a fixed system prompt. The cwd is `<data>/communicator/`, the environment is
cleared down to PATH, HOME, USER, LOGNAME, LANG and TMPDIR, the prompt goes on stdin, and the
process group is killed after 180 s. Stream events become steps of the session `communicator`;
the `result` event becomes the reply via `post_message`.

The MCP server (`mcp.rs`) gets `MUSTER_BROKER_URL` and `MUSTER_TOKEN` and calls the broker over
loopback HTTP with the bearer: `list_workers` (GET `/api/c/workers`), `list_tasks` (GET
`/api/c/tasks`), `propose_plan` (POST `/api/c/plans`), `send` (POST `/api/c/send`). Worker text
in results and errors is wrapped in `<worker-output>` with `<` escaped.

Lines from the person get their own turn. Lines from sessions, and task notes (`note_task` on
Ready, Failed, Merged), are batched for 2 s into one turn; session lines are cut to 16 KB.

How a plan becomes tasks: `c_plan` resolves each worker by name or id and needs a reason.
`Broker::propose_plan` normalizes owned paths (`normalize_path`: repo-relative, no `..`, `~` or
leading `/`), refuses a task with no paths, and refuses overlaps with each other or with running
tasks (`overlaps`, by segment). The plan is stored as Proposed. Only the person can approve
(`decide_plan`); then each plan task becomes a Queued task with its own secret, and
`start_queued` runs.

### Leases and the vault

The vault (`vault.rs`) holds one thing: the token from `claude setup-token`, sealed in
`vault.json`, with an end date (default 365 days). The key is in the Keychain (service
`muster-vault`, account the data folder) or in `vault.key`. `watch_vault` raises "Sign in again"
once per token when fewer than 7 days are left.

- Stage 1: the vault is empty. `lease_for` returns nothing and the agent uses the worker's own
  login.
- Stage 2: a token is stored. By the worker's `agent_login`: `BrokerProxy` gets a `Lease` (base
  URL `http://127.0.0.1:<port>/lease/anthropic` and a random `muster-lease-...` bearer);
  `BrokerEnv` gets the token itself for the agent's environment; `Own` gets nothing.

The credential proxy (`lease::proxy`) refuses any request with an Origin, looks the bearer up by
its blake3 hash, swaps it for the vault token, merges the `oauth-2025-04-20` beta header, drops
hop-by-hop and credential headers, and streams the answer back. Unknown or revoked bearers get
403, never 401. At most 8 requests per lease are in flight. A lease is revoked when its session
ends, its task stops or merges, or its worker is gone for 60 s; open streams are cut.

### The forge

`Forge` (`forge.rs`) covers sign-in, the repository, the Git upstream, credentials, opening and
merging pull requests. `StubForge` is for tests.

- `FakeForge`: a bare repository copied once from `--fake-forge REPO`, or empty with one commit.
  It is served at `/fake-forge/repo.git` behind a random Basic credential only the Git proxy has.
  Pull requests are numbered records shown at `/forge/pulls/{n}`. Merge merges the branch into
  `main` (`Merged::Done`). Sign-in needs no account (user `local`).
- `GitHubForge`: the App's RS256 JWT buys one installation token per task for the one repository,
  with contents and pull requests write and metadata read, never workflows. Tokens are cached
  until 10 minutes before expiry and revoked with `DELETE /installation/token` at task end.
  Sign-in is the App's OAuth flow; the installation must be on exactly one repository. Pull
  requests get a handoff block (`pull_body`) and the label `muster`. Merge returns
  `Merged::OnForge`: the person merges on github.com.

### The Git proxy wiring

The proxy itself is the `muster-git-proxy` crate. `git.rs` wires it in. Each task gets a 64-hex
secret (`new_secret`), stored in `secrets` and `task_secret` and as a `secret` record. The
worker's only Git URL is `http://127.0.0.1:<port>/git/{secret}/repo.git` (`git_url`).
`git_binding` resolves a secret to a `Binding` only while the task has not ended (Merged, Failed,
Stopped) and its worker is connected; it adds the forge's upstream and credential. With no
credential yet it starts `prepare_git` and refuses this try. `end_git` kills the secret and calls
`forge.release` when a session ends or the task stops or merges. `refresh_git` keeps running
tasks' credentials fresh.

### Serving the web UI

`web::static_file` is the fallback route. It serves files from `web/dist`, embedded with
`rust-embed` at build time, and `index.html` for any other path so the SPA router handles it.
Unknown `/api` paths get a JSON 404. If the UI was not built, a short page says how to build it.

## Security boundaries enforced here

| Boundary | Where | What |
|---|---|---|
| Host check | `api.rs` `host_check` | Outermost layer on every route, Git proxy and fake forge included. Only `127.0.0.1:<port>` or `localhost:<port>`; else 421, audited. |
| `x-muster: 1` | `api.rs` `csrf` | Every `/api/` request other than GET, HEAD and OPTIONS; else 403. |
| Caller | `api.rs` `authenticate`, `caller` | Bearer: the communicator, compared in constant time, refused outside `/api/c/`. Else the cookie: the person. Else 401. |
| Cookie | `api.rs` `auth_callback` | `muster_session`, 32 random bytes, `HttpOnly; SameSite=Lax`, memory only, no expiry. The OAuth `state` must come back. |
| Origin | `relay.rs` `screen_ws`, `registry.rs`, `lease.rs` | The screen WebSocket needs our own Origin. `/worker` refuses a foreign one. The lease proxy refuses any. |
| Setup | `api.rs` `signed_in` | `/setup/github` and its callback need the cookie. |
| Worker identity | `relay.rs`, `state.rs` | Worker id from the connection; every session in a frame bound to that connection. |

Never logged: Git URLs and `/git/{secret}` paths (no request-tracing layer, see the note in
`git.rs`), lease bearers (only hashes are kept), the vault token (marked sensitive, never
audited or returned), the communicator token (in a 0600 file and the MCP child's environment).
`muster_proto::LOG_QUIET` keeps wire crates quiet even at trace level. Message text is stored as
chat but never written to the audit log.

## Tests

Run with `cargo test -p muster-broker` (`git_e2e.rs` needs `git`). `tests/common/mod.rs` starts
a broker on port 0 and fake workers over real WebSockets.

| File | Covers |
|---|---|
| `tests/api.rs` | Policy (T-04), `x-muster`, Origin checks, screen relay and control, first answer wins, offline queue, message sessions, peer calls, SPA fallback, health, retry, pause across reconnect, task audit. |
| `tests/pairing.rs` | Codes for unknown keys, wrong or foreign signatures, reject, pairing removed on disconnect, pings keep it. |
| `tests/session_binding.rs` | T-06: frames for unbound or other workers' sessions dropped, re-bind after reconnect, oversize frame closes the connection. |
| `tests/git_e2e.rs` | Fake forge with real `git`: clone, push own branch, push to main refused, pull request, merge; own session Git URL; secret dead while offline; Ready and Merged survive a session end. |
| `tests/github.rs` | `GitHubForge` against a local fake GitHub: JWT from PKCS#1 and PKCS#8, scoped and cached tokens, revoke, handoff block and label, sign-in state, App setup. |
| `tests/lease.rs` | Credential proxy against a fake upstream: bearer swap, streaming, revoke on session end and task stop, in-flight limit, `BrokerEnv`, vault routes for the person only, nothing secret in logs. |
| `tests/communicator.rs` | `ClaudeCommunicator` with a fake `claude`: steps and reply, plans valid and refused, `send`, timeout kills the group, queued turns, bearer-only routes, coalesced notes. `real_claude_turn` is `#[ignore]`. |
| `tests/review_auth.rs` | Fixed review findings: frames reviving a stopped task, id shadowing, widening a planned task's paths, DNS rebinding, audit tail cut. |
| `tests/review_communicator.rs` | Fixed review findings: unwrapped tool errors, path tricks, turn flooding, prompt write timeout, bearer on `/api/say`, name shadowing, bad UTF-8 in MCP. |

The review tests keep the names of the findings and now pass. Most `src/` files also have
unit tests.

## Differs from the spec, and known limits

Against `contract.md`:

- The API table lacks routes the code serves: GET `/api/health` (no sign-in, counts only), POST
  `/api/tasks/{id}/retry`, `/pause`, `/resume`, GET `/forge/pulls/{n}`, the fake forge's
  `/fake-forge/...`, and the `task` filter on GET `/api/audit`. The `/api/c/*` routes appear only
  in its Communicator section.
- POST `/api/pairings/{id}/confirm` returns the `Worker`, not `{}`. Reject returns `{}`.
- The `x-muster` check covers `/api/` only and skips HEAD and OPTIONS as well as GET.
- The pairing code takes the first 8 bytes of the hash mod 1,000,000, not "the first 6 digits".

Against the spec:

- System parts, Vault: the GitHub App private key and client secret are plain 0600 files
  (`github-app.pem`, `github-app.json`), not encrypted. The vault holds only the Claude token.
- Data model, Lease: a lease has no end time and is never renewed. It lives until revoked.
- `BrokerEnv` sends the vault token itself to the worker, so in that mode the token leaves the
  broker.
- System parts, Registry: no labels, health or free slots, and no worker picking. The
  communicator names the worker in the plan, and a worker runs any number of tasks at once.
- System parts, Relay ("without storing it"): chat lines, @messages and peer `send` text are
  stored as `message` records, and queued text as `queued` records.
- Data model, Audit event route: only `kept` and `passes through` are used, never `direct`.
- Data model, Worker state: the broker never sets Asleep. A worker that sleeps shows Offline and
  its tasks pause.
- Data model, Policy rule: no scopes, effects or labels. Peer calls are always allowed (ADR-021).

Known limits in the code:

- Sessions are not persisted. After a broker restart a running task is Paused and no code path
  resumes it (Resume needs the in-memory "paused by the person" set, re-bind needs the
  session). It can be stopped and retried.
- Cookies live in memory with no expiry: a restart signs the person out, a cookie never ends.
- Pending pairings, the offline queue and the communicator's turn queue are not bounded.
- With GitHub, a merge on github.com is not reported back, so the task stays Ready.
- GET `/api/audit` reads only the last 10,000 events, from memory.

## Source map

- `crates/muster/src/main.rs`: `muster broker`, `lock_data`, `shutdown_signal`.
- `crates/broker/src/lib.rs`: `Config`, `Broker::open`, `Broker::serve`.
- `crates/broker/src/api.rs`: `router`, `host_check`, `csrf`, `authenticate`, `propose_plan`.
- `crates/broker/src/registry.rs`: `worker_ws`, `handshake`, `confirm_pairing`.
- `crates/broker/src/relay.rs`: `handle_frame`, `start_queued`, `deliver`, `screen_ws`.
- `crates/broker/src/state.rs`: `State::load`, `resolve`, `normalize_path`, `overlaps`.
- `crates/broker/src/audit.rs`: `Audit::open`, `writer`, `verify`.
- `crates/broker/src/communicator.rs` and `crates/broker/src/mcp.rs`: `run_turn`, `args`,
  `serve_from_env`.
- `crates/broker/src/lease.rs` and `crates/broker/src/vault.rs`: `proxy`, `lease_for`,
  `Vault::put`.
- `crates/broker/src/git.rs`, `crates/broker/src/forge.rs`, `crates/broker/src/forge/`:
  `git_binding`, `end_git`, `FakeForge`, `GitHubForge`.
