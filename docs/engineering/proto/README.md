# proto

`crates/proto` (package `muster-proto`) holds the types that cross a process boundary: the frames
between a worker and the broker, the JSON the website reads and sends, the IDs, and a few shared
limits. It has no I/O and no clock. Every other crate depends on it; it depends only on `serde`,
`serde_json` and `ts-rs`.

How the routes and frames are used end to end is in [`contract.md`](../contract.md). This file
says what the types are and how to change them.

## No I/O, no clock

Times are milliseconds since the Unix epoch, passed in by the caller. The rule (spec, "Rust:
workspace layout and rules", rule 1) is enforced twice:

| Check | Where | What it refuses |
|---|---|---|
| clippy `disallowed-methods` and `disallowed-types` | `crates/proto/clippy.toml` | `Instant::now`, `SystemTime::now`, `thread::sleep`, `std::net` sockets and `to_socket_addrs` |
| `cargo xtask check-boundaries` | `xtask/src/main.rs` (`PURE`, `NET_OR_CLOCK`) | `muster-proto` reaching `tokio`, `axum`, `hyper`, `reqwest`, `tungstenite`, `rustls` and the rest of the list, directly or through another crate |

CI runs both: the `clippy` job with `-D warnings` and the `boundaries` job
(`.github/workflows/ci.yml`).

## Shared constants (`crates/proto/src/lib.rs`)

| Constant | Value | Used by |
|---|---|---|
| `MAX_FRAME` | 16 KiB | `crates/broker/src/registry.rs`: max WebSocket message and frame size on `/worker` |
| `MAX_SCREEN_CHUNK` | 8 KiB | Largest pty chunk in one `Screen` frame, and the cap on a `Say` text in the broker |
| `LOG_QUIET` | log directives | Added last by every process so `RUST_LOG=trace` never prints whole frames (they carry lease bearers and Git proxy secrets) |

## Worker protocol (`crates/proto/src/worker.rs`)

One JSON object per WebSocket text frame on `ws://127.0.0.1:7777/worker`. Both enums are tagged
with `type` in snake case, for example `{"type":"proof","signature":"..."}`. Unknown fields are
ignored, so a frame cannot name its sender: the broker binds the worker id to the connection and
checks every `session` against the sessions it started on that connection.

### Worker to broker: `WorkerMsg`

| Frame | Fields that matter | When it is sent |
|---|---|---|
| `hello` | `public_key` (ed25519, base64), `name`, `folder`, `scope`, `agent_login`, `version` | First frame on every connection |
| `proof` | `signature` over the challenge nonce | After `challenge` |
| `session_started` | `session` | The session from `start_session` is running |
| `event` | `session`, `event` (`api::Step`) | A step from hooks or the transcript, never from the screen |
| `screen` | `session`, `data` (base64 pty bytes, at most `MAX_SCREEN_CHUNK` before encoding) | Pty output, and the answer to `snapshot` |
| `permission_ask` | `session`, `approval`, `tool`, `summary` | The agent wants something the policy does not allow; the session waits |
| `permission_answered_in_tab` | `session`, `approval`, `allowed` | The person answered in the tab, so the website closes the prompt |
| `own_session` | `session`, `title`, `paths` | The person typed into an agent in the tab and it began changing files (F-8) |
| `owned_paths` | `session`, `paths` | More paths an own session changes |
| `say` | `session`, `to`, `text` | A session sends a message to a worker, a session or the communicator |
| `pushed` | `session`, `head`, `summary` | The branch was pushed through the Git proxy; the broker opens the pull request |
| `session_ended` | `session`, `outcome` (`done`, `failed`, `stopped`) | The agent run ended |
| `attach_control` | `session`, `taken` | `muster attach` took or gave back control (F-9) |

### Broker to worker: `BrokerMsg`

| Frame | Fields that matter | When it is sent |
|---|---|---|
| `challenge` | `nonce` (base64) | After `hello` |
| `pair_pending` | `code` | Unknown key: the tab shows the code; the person confirms it on the website |
| `welcome` | `worker`, `name` | Known key, or after the person confirms |
| `rejected` | `reason` | Pairing refused or the proof failed |
| `start_session` | `StartSession`: `session`, `task`, `parent`, `title`, `prompt`, `git_url`, `base`, `owned_paths`, optional `lease`, optional `lease_env` | A task starts on this worker |
| `input` | `session`, `data` (base64) | Bytes typed on the website after Take control |
| `deliver` | `session`, `from`, `text` | A message for a running session from the person, the communicator or a peer |
| `decide` | `session`, `approval`, `allow` | The person answered a permission prompt on the website |
| `snapshot` | `session` | A view opened; send the current screen |
| `resize` | `session`, `cols`, `rows` | The screen view changed size |
| `stop`, `pause`, `resume` | `session` | Stop the agent; SIGSTOP or SIGCONT its process group |
| `own_session_task` | `session`, `task` | An own session got its task and branch |
| `own_session_git` | `session`, `git_url` | The Git proxy URL for that own session. Until it arrives the worker only commits locally |

In `StartSession`, `git_url` is `http://127.0.0.1:7777/git/{secret}/repo.git` (see
[`git-proxy`](../git-proxy/README.md)). `lease` is `Lease { base_url, bearer }` for the broker's
credential proxy (ADR-026); `lease_env` is the fallback token for `CLAUDE_CODE_OAUTH_TOKEN`. Both
lease fields are left out of the JSON when empty, so older frames still parse.

## Browser API types (`crates/proto/src/api.rs`)

| Type | Used by |
|---|---|
| `Me`, `ForgeKind` | GET `/api/me` |
| `Snapshot` | GET `/api/snapshot`: workers, pairings, tasks, sessions, approvals, plans, messages, repository |
| `Live` | GET `/api/live`: one SSE `data:` line per event, tagged with `type` (`worker`, `worker_gone`, `pairing`, `pairing_gone`, `task`, `session`, `step`, `approval`, `plan`, `message`, `audit`, `vault`) |
| `Worker`, `WorkerState`, `WorkerSettings` | Snapshot and `Live::Worker`; PUT `/api/workers/{id}/settings` takes `WorkerSettings`, returns `Worker` |
| `Pairing` | Snapshot and `Live::Pairing` |
| `Task`, `TaskStatus`, `TaskKind`, `PullRequest` | Snapshot and `Live::Task`; returned by `/api/tasks/{id}/stop`, `retry`, `pause`, `resume`, `merge` |
| `Session`, `SessionState` | Snapshot and `Live::Session`; returned by POST `/api/sessions/{id}/control` |
| `Control` | Body of POST `/api/sessions/{id}/control` |
| `Step`, `StepKind` | GET `/api/sessions/{id}/steps`, `Live::Step`, and the worker's `event` frame |
| `Approval`, `ApprovalState`, `Decide` | POST `/api/approvals/{id}` takes `Decide`, returns `Approval`; `Live::Approval` |
| `Plan`, `PlanTask`, `PlanState` | `/api/plans/{id}/approve` and `reject`; `Live::Plan` |
| `Message`, `Say` | POST `/api/say` takes `Say`, returns `Message`; `Live::Message` |
| `AuditEvent` | GET `/api/audit?after={seq}`, `Live::Audit` |
| `VaultStatus`, `VaultPut` | GET `/api/vault`; PUT `/api/vault/claude` takes `VaultPut`; `Live::Vault` |
| `ApiError` | JSON body of every API error |

Status words follow the spec's Vocabulary: `TaskStatus` and `WorkerState` are the words the
person sees (Needs you, Failed, Working, Ready, Asleep, Offline, plus Queued, Merged, Paused,
Stopped for tasks).

## IDs and `Secret`

The `id!` macro in `lib.rs` makes `WorkerId`, `TaskId`, `SessionId`, `ApprovalId`, `PlanId` and
`MessageId`: newtypes over `String`, serialized as a plain string, exported to TypeScript.
`TaskId::branch()` returns `muster/<task>`, the only branch the task may push (ADR-008).
`WorkerScope`, `AgentLogin` (`broker_proxy` by default, `broker_env`, `own`) and `Agent`
(`claude` by default, `codex`) live next to them.

`Secret` (in `worker.rs`) wraps a string that is serialized as is but prints
`Secret(<redacted>)` in `Debug`, so a logged frame cannot leak it. `Lease::bearer` and
`StartSession::lease_env` use it.

## TypeScript types

- Every API type, every ID, `WorkerScope`, `AgentLogin`, `Agent` and `Outcome` derives `TS` with
  `#[ts(export)]`. The worker frames do not: the web UI never sees them.
- ts-rs (version 12, `serde-compat`) writes one file per type when `cargo test -p muster-proto`
  runs. `.cargo/config.toml` sets `TS_RS_EXPORT_DIR` to `web/src/gen`.
- The files in `web/src/gen/` are committed and imported by the UI (`web/src/api.ts`,
  `web/src/live.ts` and others). Never edit them by hand.
- CI: the `test` job runs `cargo test --workspace --locked`, then `git diff --exit-code web/src/gen`.
  A changed type whose file was not regenerated and committed fails the build.
- `u64` and `i64` fields carry `#[ts(type = "number")]` (or `"number | null"`) so they are numbers,
  not `bigint`, in TypeScript.

## How to add a frame or a field

1. Add the variant or field in `worker.rs` or `api.rs`. Use an existing ID type, not `String`, for
   an ID. Use `Secret` for anything a log must never show.
2. A new field on a frame that older peers send or read: give it `#[serde(default)]`, and
   `skip_serializing_if = "Option::is_none"` when it is optional, as `StartSession::lease` does.
3. Never add a field that says who sent the frame. Identity comes from the connection.
4. Keep a frame under `MAX_FRAME` (16 KiB) once serialized. Split large data, as `Screen` does.
5. A new API type: derive `TS` and add `#[ts(export)]`; mark 64-bit integers as `number`.
6. Run `cargo test -p muster-proto` and commit the new or changed files in `web/src/gen/` in the
   same commit.
7. Handle the frame in the broker (`crates/broker/src/registry.rs`, `relay.rs`) and the worker,
   and update [`contract.md`](../contract.md) if a route or a flow changed.

## Known limits

- `StartSession::git_url` and `BrokerMsg::OwnSessionGit::git_url` are plain `String`s that carry
  the Git proxy secret, so `Debug` of those frames prints it. `LOG_QUIET` keeps the WebSocket and
  HTTP crates from logging frames, but nothing stops a `?frame` in a log line.
- `Live::WorkerGone` is in the type and handled by the UI, but the broker never sends it.
- `git diff --exit-code web/src/gen` does not see a new untracked file, so a brand new type that
  was generated but not committed passes CI until the UI imports it and the web job fails.
- There is no fuzz target for the frame decoder (spec, "Security review: tests to write first",
  T-13 and T-20). The size cap is the WebSocket limit in the broker.
