# Alpha local: how the parts fit

The wire and API contract of the first build, as built (plan: `docs/projects/alpha-local/plan.md`).
The spec and the ADRs win over this file; the code and this file must agree. The whole system is
in `architecture.md`, and each part in its own folder here.
Wire and API types are in `crates/proto`; this file says how they are used.

## Processes

| Command | What runs |
|---|---|
| `muster broker` | axum on `127.0.0.1:7777` only. SQLite and the audit log in `~/.muster/broker/`. Serves the SPA, the API, the worker WebSocket and the Git proxy. Starts the communicator. |
| `muster worker` | Run in a terminal tab inside a folder. Key in `<folder>/.muster/worker.json` (0600). Connects to `ws://127.0.0.1:7777/worker`. Runs each session's agent in a pty it owns; the tab shows the session it is attached to. |
| `muster attach <session>` | Same computer: shows a session's live screen from the worker's local socket. |
| `muster mcp` | Started by an agent as an MCP server (stdio). Gives the agent peer tools. Never started by hand. |

## Pairing (F-1, R-01, CLAUDE.md decisions)

1. Worker sends `Hello` (public key, folder name, scope, agent login). Broker sends `Challenge`, worker sends `Proof`.
2. Known key: `Welcome`. Unknown key: broker makes a code from the challenge nonce and the public key
   (the first 8 bytes of a blake3 hash as a number, modulo 1,000,000, shown as `123-456`), sends `PairPending`, and lists a `Pairing` on the website.
3. The tab prints the code. The person confirms on the website (`POST /api/pairings/{id}/confirm`).
   Broker stores the public key, sends `Welcome`. Nothing is trusted before that.
4. Identity: the worker id is bound to the WebSocket. Every `session` in a worker frame must be a
   session the broker started on, or registered for, that connection; otherwise the frame is dropped
   and audited. No frame can name its sender.

## Browser API (all JSON, under `/api`)

Browser requests carry a session cookie from sign-in. Every request under `/api/` other than GET,
HEAD and OPTIONS needs header `x-muster: 1` (cheap CSRF guard); WebSocket upgrades check `Origin`. Every route (API, `/worker`, `/git`,
`/lease`, `/setup`, pages) answers only `Host: 127.0.0.1:<port>` or `localhost:<port>`; any other
Host gets 421 (DNS rebinding). `/setup/github` and its callback need the signed-in cookie.

| Method and path | Body | Returns |
|---|---|---|
| GET `/api/me` | | `{ signed_in, user, repository, forge }` (`forge`: `github` or `fake`) |
| GET `/api/auth/github` | | redirect to GitHub (real forge) or straight back (fake forge) |
| GET `/api/auth/github/callback` | | sets the cookie, redirects to `/` |
| GET `/api/snapshot` | | `Snapshot` |
| GET `/api/live` | | SSE stream of `Live` |
| POST `/api/say` | `Say` | `Message` (the person's line). `@name text` goes to that worker or session; anything else to the communicator |
| GET `/api/health` | | `{ ok, workers }`, counts only, no sign-in (used by the Mac app) |
| POST `/api/pairings/{id}/confirm` | | `Worker` |
| POST `/api/pairings/{id}/reject` | | `{}` |
| POST `/api/plans/{id}/approve` and `/reject` | | `Plan` |
| POST `/api/approvals/{id}` | `Decide` | `Approval` |
| POST `/api/tasks/{id}/stop` | | `Task` |
| POST `/api/tasks/{id}/retry` | | `Task` (a new attempt `<first>-<n>` on its own branch; audited `task.retry`) |
| POST `/api/tasks/{id}/pause` and `/resume` | | `Task` (SIGSTOP or SIGCONT of the agent's process group; audited) |
| POST `/api/tasks/{id}/merge` | | `Task` (fake forge merges; GitHub: the person merges on github.com) |
| PUT `/api/workers/{id}/settings` | `WorkerSettings` | `Worker` |
| GET `/api/sessions/{id}/steps` | | `Step[]` (memory only, last 500) |
| POST `/api/sessions/{id}/control` | `{ take: bool }` | `Session` (the UI asks for confirmation first; audited) |
| WS `/api/sessions/{id}/screen` | binary in only while controlled | binary pty bytes: a snapshot first, then changes |
| GET `/api/audit?after={seq}&task={id}` | | `AuditEvent[]`, both filters optional; `task` selects that task's lines (its Details tab) |
| GET `/api/vault` | | `VaultStatus` (the person only) |
| PUT `/api/vault/claude` | `VaultPut` | `VaultStatus`; the token is never logged, audited or returned |
| GET `/api/c/workers`, `/api/c/tasks`; POST `/api/c/plans`, `/api/c/send` | | The communicator's routes, its token only (see Communicator) |
| any `/lease/anthropic/*` | | credential proxy to Anthropic (ADR-026): per-session bearer, no cookie, no `x-muster` |
| GET `/forge/pulls/{n}` | | the fake forge's page for one pull request |
| `/fake-forge/...` | | the fake forge's bare repository over smart HTTP, for the Git proxy's upstream |

## Git (ADR-008, ADR-019)

- Each task gets a random secret. The worker's clone and push URL is
  `http://127.0.0.1:7777/git/{secret}/repo.git`. The secret maps to exactly one task; the proxy
  allows only `refs/heads/muster/{task}`. A secret resolves only while its task's worker is
  connected. No GitHub token ever reaches the worker.
- Upstream is the forge: GitHub with an installation token added by the proxy, or the fake forge
  (a bare repository under `~/.muster/broker/fake-forge/` served by `git http-backend`).
- After `Pushed`, the broker opens the pull request through the forge trait.

## Sessions and agents

- The worker starts `claude` in a pty in the task worktree `<folder>/.muster/worktrees/{task}` on
  branch `muster/{task}`, with a settings file we write (hooks to the worker's unix socket) and
  repository agent config turned off (details from SP-2).
- Environment is an allowlist: PATH, HOME, USER, LOGNAME, LANG, SHELL, TMPDIR, plus `TERM=xterm-256color`,
  `MUSTER_SESSION` and `MUSTER_HOOK_TOKEN` (the session's token for the hook and MCP sockets), what the
  login stage needs, and `GH_CONFIG_DIR` set to an empty per-session folder. GitHub tokens are never passed. HOME stays the
  real one: an empty HOME logs claude out (login stage 1).
- Every task prompt starts with a fixed preamble (branch, Muster commits and pushes, no remote, the send
  tool). Every branch is fetched to `origin/*` at start and before each message. The proxy URL is
  passed through `GIT_CONFIG_*` environment variables (`url.<url>.insteadOf`), so it is in neither argv nor `.git`.
- Sessions start with `--permission-mode acceptEdits`. The settings file holds empty `attribution` and
  permission rules. Four exact git read commands are allowed (`git status`, `git diff`,
  `git diff --stat`, `git log --oneline -20`). Any other git command, `git commit` included, asks.
  gh, push, remote, config and credential folders are denied.
- Steps come from hooks/transcript, never from the screen. Permission prompts become `PermissionAsk`;
  the website or the tab can answer; whichever answers first wins and the other side is told.
- Messages to a session (`Deliver`) are typed into its pty at once (Claude Code queues typed input),
  and held only while a permission dialog is open, so its keys cannot answer it.
- When the agent is done, the worker commits, pushes through the proxy and sends `Pushed`.

## Communicator

Recommended in the spec, not confirmed: a Claude session started next to the broker. In this build the
broker runs `claude -p --output-format stream-json --resume <id>` per chat turn in
`~/.muster/broker/communicator/`, with `muster mcp --communicator` as its only tools:
`list_workers`, `list_tasks`, `propose_plan`, `send`. The communicator's token works only on
`/api/c/*` (T-04). A plan is checked by broker code (workers exist, owned paths are repo-relative
and do not overlap) before it shows. Lines from sessions share one queued turn (16 KB at most).

## Audit

Append-only, hash-chained lines in `~/.muster/broker/audit.log`, written by one task that batches
records and flushes on 50 ms or 256 records (group commit). Never one fsync per record. After
each batch the head (seq and hash) is stored in the database; a broker does not start on a log
that is shorter than or differs from it.
