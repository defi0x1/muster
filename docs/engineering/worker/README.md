# Worker

A worker is one `muster worker` process. It serves one folder and runs in a terminal tab
inside that folder (ADR-014). It pairs with the broker over a WebSocket, runs each session's
agent (Claude Code) in a pty it owns, turns the agent's hook events into steps, and when a turn
ends it commits and pushes the task branch through the broker's Git proxy, so every task comes
back as a pull request. The code is the `muster-worker` crate in `crates/worker/`. Frames and
routes are in [`../contract.md`](../contract.md); this page does not repeat them.

## Where it runs

`run` in `crates/worker/src/lib.rs` starts in `--folder` (default: the current folder) and
creates this layout:

| Path | What it is | Mode |
|---|---|---|
| `<folder>/.muster/` | Everything the worker keeps | 0700 |
| `.muster/.gitignore` | `*`, so the folder's own repository ignores it | default |
| `.muster/worker.json` | ed25519 secret and public key, base64 | 0600, refused if group or others can read it |
| `.muster/worker.log` | The worker's log (`MUSTER_LOG` sets the filter). Never written to the tab | default, inside the 0700 folder |
| `.muster/repo/` | One clone for the folder: `git init` plus a fetch, with no remote | default |
| `.muster/worktrees/<task>/` | One worktree per task, on branch `muster/<task>` | default |
| `.muster/worktrees/own-<hex>/` | An own session's worktree, first on `muster/tmp-<hex>` | default |
| `.muster/sessions/<session>/settings.json`, `mcp.json` | The files passed to `claude` | 0600 |
| `.muster/sessions/<session>/gh/` | Empty `GH_CONFIG_DIR` | default |
| `.muster/sessions/<session>/claude/` | Empty `CLAUDE_CONFIG_DIR`, only for a lent login | 0700, `.claude.json` 0600 |
| `$TMPDIR/mw-<hex>.sock` (or `/tmp/` if too long) | One hook and MCP socket per session | umask, guarded by a token |
| `~/.muster/attach/<pid>.sock` | The worker's `muster attach` socket | 0600 in a 0700 folder |

Hook sockets live in `$TMPDIR` because macOS limits unix socket paths to 104 bytes
(`os::hook_socket_path`).

Flags (`Args`): `--broker` (default `ws://127.0.0.1:7777/worker`), `--folder`, `--name` (default:
the folder name) and `--slots` (default 3, the number of sessions that may run at once; more than
3 is untested). A `StartSession` over the limit gets a Notice and `SessionEnded { Failed }`.

Processes in one session:

```mermaid
flowchart LR
  subgraph tab["Terminal tab"]
    W["muster worker"]
  end
  B["broker 127.0.0.1:7777"]
  C["claude (pty, cwd = worktree)"]
  H["muster hook --sock"]
  M["muster mcp --session --sock"]
  A["muster attach &lt;session&gt;"]
  W -- "WebSocket /worker" --> B
  W -- "pty master" --> C
  C -- "one run per hook event" --> H
  C -- "stdio JSON-RPC" --> M
  H -- "$TMPDIR/mw-hex.sock + token" --> W
  M -- "same socket + token" --> W
  A -- "~/.muster/attach/pid.sock" --> W
  W -- "git fetch and push, /git/secret" --> B
  C -. "lent login: /lease/anthropic" .-> B
```

`muster hook` and `muster mcp --session` are the same binary as the worker
(`std::env::current_exe`), started by the agent, never by hand. The agent program is `claude`,
or the words of `MUSTER_AGENT_CMD` when it is set (the tests use this for the fake agent).

## Module map

| Module | File | What it does |
|---|---|---|
| lib | `crates/worker/src/lib.rs` | `run`: folder setup, logging, the main loop over broker frames, tab keys, signals and ended sessions; `on_broker`, `on_keys`, shutdown |
| conn | `crates/worker/src/conn.rs` | The WebSocket: Hello, Challenge, Proof, pairing, Welcome, then frames both ways; reconnect and the offline queue |
| identity | `crates/worker/src/identity.rs` | `Identity`: load or create the ed25519 key, sign the nonce |
| session | `crates/worker/src/session.rs` | One session: worktree, settings, socket, pty, the `Actor` that handles hooks, approvals, delivers, stop, pause and finish |
| events | `crates/worker/src/events.rs` | Pure functions: hook JSON to `Step`s, tool summaries, edited paths, the permission reply |
| hook | `crates/worker/src/hook.rs` | `muster hook`: stdin JSON plus the token to the session socket, the reply to stdout |
| mcp | `crates/worker/src/mcp.rs` | `muster mcp --session`: a small MCP server on stdio with `send` and `whoami` |
| git | `crates/worker/src/git.rs` | Clone, fetch, worktree, commit and push; the secret URL kept out of argv and `.git` |
| lease | `crates/worker/src/lease.rs` | `Login`: own login, broker proxy or broker env, and the environment each adds |
| tab | `crates/worker/src/tab.rs` | `Tab`: the status view or one session's live screen; Ctrl-] cycles |
| attach | `crates/worker/src/attach.rs` | The attach socket (`Hub`, `serve`) and the `muster attach` client |
| os | `crates/worker/src/os.rs` | Process tree kill, tagged process kill, pause, raw mode, tab size, socket paths |
| error | `crates/worker/src/error.rs` | `Error` for the crate; `run` turns it into `anyhow` |
| bin | `crates/worker/src/bin/muster-worker.rs` | Stand-alone `muster-worker worker|hook|mcp` for the tests |

## How it works

### Identity and pairing

`Identity::load_or_create` reads `.muster/worker.json` or writes a new key with `create_new` and
mode 0600. `conn::connect_once` sends `Hello` (public key, name, the full folder path, scope
`Folder`, agent login, version), waits up to 10 s for `Challenge`, signs the nonce
(`Identity::sign_nonce`) and sends `Proof`. Then it waits as long as it takes: `PairPending`
prints "Confirm this code on the website: 123-456" in the tab, `Welcome` names the worker,
`Rejected` shows the reason. Nothing else is sent before `Welcome`.

### Connection loop and reconnect

`conn::run_connection` reconnects for ever. `backoff(n)`: the first retry is immediate, then
`250 ms << n` capped at 8 s, with the upper half jittered. A connection that reached `Welcome`
resets the count. Frames sent while offline wait in a queue of at most 10,000 (oldest dropped);
`Screen` frames are never queued, since a snapshot redraws the screen. After the next `Welcome`
the worker first sends `SessionStarted` for every live session (`LiveSessions`) so the broker
binds them to the new connection, then the queue. It pings every 10 s and drops a connection
silent for 35 s. Frames over `MAX_FRAME` are dropped and logged.

### Starting a session

`session::start` runs `prepare`, then the `Actor`:

1. **Clone and worktree.** Under one `git_lock`, the worker inits `.muster/repo` if needed and
   fetches every branch from the task's Git URL into `refs/remotes/origin/*`. `git::add_worktree`
   makes `.muster/worktrees/<task>` on `muster/<task>` from `origin/<base>`, reuses an existing
   branch or a worktree the clone registered, and refuses anything else at that path (a planted
   `.git` file, a symlink). A task id with `/` or a leading `.` is refused.
2. **Environment.** `cmd.env_clear()`, then `session_env`: `ENV_ALLOW` (PATH, HOME, USER,
   LOGNAME, LANG, SHELL, TMPDIR) minus `ENV_NEVER` (GitHub token names), `TERM=xterm-256color`,
   `GH_CONFIG_DIR` set to the empty `gh/` folder. Then the login's variables, `MUSTER_HOOK_TOKEN`
   (32 hex characters) and `MUSTER_SESSION=<session>`.
3. **Arguments** (`agent_args`): `--setting-sources ""`, `--strict-mcp-config`,
   `--mcp-config <mcp.json>`, `--allowedTools mcp__muster__send,mcp__muster__whoami`,
   `--permission-mode acceptEdits`, `--settings <settings.json>`, then the prompt. A task prompt
   is `preamble(branch)` plus the broker's prompt; a prompt that starts with `-` gets a space.
4. **Settings** (`session_settings`): a command hook `muster hook --sock <sock>` for the ten
   events in `HOOK_EVENTS` (`PermissionRequest` with a 600 s timeout), `attribution` empty for
   commits and pull requests, and `permissions(muster_dir)`: allow only the exact commands
   `git status`, `git diff`, `git diff --stat`, `git log --oneline -20`; deny `gh`, `git push`,
   `git remote`, `git config`, git options that reach outside the worktree (`-c`, `--no-index`,
   `--output`, `--exec-path`, `--upload-pack`, `--template`), Read and Edit of `~/.ssh`,
   `~/.aws`, `~/.config`, `~/Library/Keychains`, `~/.muster` and the worker's own key, log,
   clone and sessions; `blockReadsOutsideWorkingDirectories` and
   `blockWritesOutsideWorkingDirectories` on.
5. **MCP config** (`mcp_config`): one stdio server, `muster mcp --session --sock <sock>`.
6. **Login** (`lease::Login::from_start`): a `lease` in `StartSession` means `Proxy`
   (`ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN` = the per-session bearer); a `lease_env` means
   `Env` (`CLAUDE_CODE_OAUTH_TOKEN`); neither means `Own` (nothing added). A lent login also gets
   `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` and a fresh `CLAUDE_CONFIG_DIR` holding only
   `{"hasCompletedOnboarding": true}`, so the computer's own login is never used.
7. **pty.** portable-pty at the tab's size (or 100x40), a vt100 parser with 1000 lines of
   scrollback. Three plain threads: a reader (screen to vt100, broker, tab and attach), a writer
   and a waiter.

**Folder trust.** When the screen shows the trust dialog, `on_trust` checks that the cwd's real
path is inside `.muster/worktrees`. If so it presses Down until "Yes" is selected, then Enter
(Enter alone would choose "No, exit"). Any other folder: a Notice, and the session stops.

### Hook events to steps

`serve_hooks` accepts one connection per hook run, reads one JSON line, removes and checks
`muster_token` (constant-time compare; a wrong token is refused and logged), and hands it to the
actor. `events::to_steps` maps the SP-2 driver contract:

| Hook event | Step |
|---|---|
| `SessionStart` | Notice "Agent started (model)" |
| `UserPromptSubmit` | Prompt |
| `PreToolUse` | Tool, with a one-line summary (command, file, pattern, url, or the input JSON) |
| `PermissionRequest` | Permission, plus a `PermissionAsk` frame |
| `PostToolUse` | ToolDone |
| `Notification` | Notice with the message |
| `SubagentStart`, `SubagentStop` | Notice; skipped when `agent_type` is empty (claude's helper) |
| `Stop` | Reply with the last message; Done only when `background_tasks` is empty |
| `SessionEnd` | Notice with the reason |

Step text is cut to 2,000 characters (`MAX_TEXT`). An idle `Stop` sets the tab state to idle and
calls `finish`.

### Approvals from the tab or the website

On `PermissionRequest` the actor matches the last `PreToolUse` with the same tool and input to
learn its `tool_use_id` (the request has none), makes an approval id `a-<hex>`, sends
`PermissionAsk`, and keeps the hook connection open. The first answer wins:

- **Website.** `Decide` writes `permission_reply(allow)` to the held hook; deny says "Denied on
  the Muster website". A `Decide` for an unknown or closed approval is ignored and logged.
- **Tab, yes.** A `PostToolUse` with that `tool_use_id` closes the approval.
- **Tab, no.** While an approval is open, every 300 ms `tail_transcript` reads transcript lines
  written since the approval opened and looks for `toolDenialKind: "user-rejected"` with that
  `tool_use_id`. A new `UserPromptSubmit` also closes every open approval as rejected.

A tab answer releases the hook with an empty reply and sends `PermissionAnsweredInTab`.
`Deliver` messages that arrive while an approval is open are held (their keys would answer the
dialog) and typed once none is open.

### Messages to a session

`Deliver` first fetches every branch again (if the session has a Git URL), then
`type_message`: newlines become spaces, control characters are removed, the text is typed, then
a 400 ms pause, then Enter. A sender other than the person is shown as `[message from X] text`
(`delivered_text`).

### Peer tools (`muster mcp`)

`crates/worker/src/mcp.rs` speaks JSON-RPC 2.0 on stdio, one message per line, and lists two
tools. `send` (`to`, `text`) becomes one request on the session socket, built from those two
fields only; the actor sends `WorkerMsg::Say` with its own session id, so the model cannot pick
the sender. Text over `MAX_SCREEN_CHUNK` is refused, and so is an own session the broker does
not know yet. `whoami` returns the worker name, session, task, branch and owned paths. Both
tools are pre-allowed with `--allowedTools`. Nothing is logged in `muster mcp`.

### Finishing a turn

`finish` runs after every idle `Stop` of a session the broker knows. `git::commit_and_push`:
`git add -A` and commit with the session title as the message, with the person's git identity
(or `Muster <muster@localhost>` if none), `core.hooksPath=/dev/null` and `--no-verify`, so no
trailer is added. It pushes `HEAD:refs/heads/<branch>` only when the head is new: not the last
pushed head and not already on an `origin/*` branch. The push goes to the name `muster-origin`,
which `GIT_CONFIG_KEY_0=url.<secret url>.insteadOf` rewrites, with
`core.logAllRefUpdates=false` and `--no-write-fetch-head`. The secret URL is therefore never in
argv, `.git/config`, a reflog or `FETCH_HEAD`, and `git::redact` hides `/git/<secret>/` in errors.
Success sends `Pushed { head, summary }` (summary = the last assistant message); the broker opens
the pull request. A refused push becomes a Notice; the work stays committed locally.

### Stop, pause and the session tag

`Stop` (from the website, `q` in the tab, or closing the tab) calls `os::kill_tree`: snapshot
the process tree by parent pid with `ps`, SIGTERM and SIGCONT the agent's group, wait up to 3 s
(`STOP_GRACE`), then SIGKILL every process group in the snapshot. Then `os::kill_tagged` kills
every process of this user whose environment holds `MUSTER_SESSION=<session>` (macOS `ps -E`,
Linux `/proc/<pid>/environ`), which catches children that double-forked out of the tree. If the
waiter never reports the exit, the session ends after 5 s anyway. The outcome is `Stopped` after
a stop, else `Done` for exit 0 and `Failed` otherwise.

`Pause` and `Resume` send SIGSTOP and SIGCONT to the agent's process group (`os::pause_group`).
Closing the tab (SIGINT, SIGHUP, SIGTERM) stops every session and waits up to 10 s.

### The terminal tab and `muster attach`

With a terminal on stdin the tab goes into raw mode (`os::enter_raw_mode`, restored on exit and
from the panic hook). The status view lists the connection line and each session with its title
and state. Keys there: `n` starts an own session, `q` or Ctrl-C quits and stops all sessions,
Ctrl-] shows the next session. In a session view every key goes to that session's pty, except
Ctrl-] (next view). SIGWINCH resizes the shown session. Without a terminal the tab only prints the
connection lines, such as the pairing code.

`muster attach <session>` finds the worker by trying each socket in `~/.muster/attach/`
(`MUSTER_ATTACH_DIR` in tests). It sends `{"session": …}`, gets `{"ok": true, "title": …}`, a
snapshot, then live bytes. It only watches until the person presses Ctrl-], then `c`, then
confirms with `y`: the client then sends `{"take": true}`, the worker reports `AttachControl`
to the broker, and keys (`{"keys": base64}`) reach the pty. Keys sent before taking control are
dropped by the worker. Ctrl-] then `d` detaches and gives control back.

### Own sessions typed in the tab

`n` starts a session with no task and no prompt in `.muster/worktrees/own-<hex>` on
`muster/tmp-<hex>`, from the clone's main, master or first branch. It needs the clone, so it fails
until the worker's first task. Until it changes a file the broker does not see it: no frames, a
permission request gets an empty reply (the tab answers), and `send` is refused. Its title is the
first line of the first prompt. The first `Edit`, `Write`, `MultiEdit` or `NotebookEdit` sends
`OwnSession { title, paths }`; later new paths send `OwnedPaths`. The broker answers
`OwnSessionTask`, and the worker renames the branch to `muster/<task>`, and `OwnSessionGit`,
which gives the push URL. From then on it commits and pushes like a task.

## Security boundaries

- **The agent's environment** holds only the allowlist, `TERM`, `GH_CONFIG_DIR`,
  `MUSTER_HOOK_TOKEN`, `MUSTER_SESSION` and the login's variables. No `CLAUDE_CODE_*` from a
  parent, no `MUSTER_LOG`, no GitHub token even if one is allowlisted by mistake (`ENV_NEVER`).
  HOME stays real, so an own login keeps working.
- **No GitHub token on the worker.** Git goes only to the broker's proxy with a per-task secret
  URL. `gh` sees an empty config folder; `gh`, `git push`, `git remote` and `git config` are denied.
- **The secret URL** is kept out of argv, the clone's config, reflogs and `FETCH_HEAD`, and out
  of error text.
- **A lent login** never puts the real token on the worker in proxy mode, and never a refresh
  token in env mode. `Secret` prints as `Secret(<redacted>)` in logs.
- **Repository agent config is off**: `--setting-sources ""` and `--strict-mcp-config`.
- **File modes**: `.muster` 0700, the key 0600 (a looser key is refused), settings and MCP files
  0600, the lent config folder 0700, the attach socket 0600 in a 0700 folder.
- **Session sockets** accept only requests that carry the session's token.
- **Never logged**: the token, the bearer, the secret URL, screen bytes and step text. The log
  never goes to the tab. `muster mcp` logs nothing.
- **No sandbox** (CLAUDE.md): the agent runs with the person's rights; cwd and the permission
  rules are the only limits.

## Tests

Run `cargo test -p muster-worker`. Tests marked `#[ignore]` run the real `claude` and use quota:
`cargo test -p muster-worker --test worker real_claude -- --ignored --nocapture`.

| File | What it covers |
|---|---|
| `crates/worker/tests/common/mod.rs` | Harness: a fake broker speaking the proto frames, a bare repository as the push target, the worker binary as a child with leaked tokens in its environment |
| `crates/worker/tests/fake_agent.py` | Fake Claude Code: reads `--settings`, runs the hooks with SP-2 JSON; prompt tokens pick the behaviour (`trust`, `write=`, `ask=`, `sleeper`, `stubborn`, `mcp`, `send=`, `fail-once`) |
| `crates/worker/tests/fake_agent.sh` | Records the environment exactly as passed, then runs the fake agent |
| `crates/worker/tests/worker.rs` | End to end: pairing and key mode, website approval to push, env allowlist and flags, tab approval and late decision, stop and tab close, reconnect and rebind, refused push and slots, hostile repo config, no secret in the clone, own session to task, peer tools, fetches, commit identity, pause, attach |
| `crates/worker/tests/review.rs` | One test per security review finding (F1 to F7): reads and git escapes outside the worktree, secret URL in reflog, a peer message answering a dialog, transcript text cancelling an approval, unauthenticated socket, daemonized child after stop |
| `crates/worker/tests/lease.rs` | The login variables that reach the agent for proxy, env and own login |

Unit tests sit in `conn.rs`, `identity.rs`, `events.rs`, `lease.rs`, `mcp.rs`, `git.rs` and
`session.rs` (exact permission rules, attribution, env, preamble, trust dialog).

## Differs from the spec, and known limits

- **Hello's agent login is fixed.** `connect_once` always sends `AgentLogin::default()`, which
  is `BrokerProxy`. ADR-015 and ADR-026 give each worker a setting; the worker has none and
  reports proxy even when it runs on its own login. The login actually used comes only from
  `StartSession`.
- **Deliver timing.** `contract.md` says a message is typed when the agent is idle, else queued.
  The worker types it at once (Claude queues typed input) and holds it only while an approval is
  open.
- **Fetch URL.** `contract.md` says the URL goes "on the command line only". The code keeps it
  off the command line and passes it through `GIT_CONFIG_*` environment variables.
- **Allowed git commands.** `contract.md` says git read and commit are allowed. Only four exact
  read commands are pre-allowed; `git commit` asks.
- **Environment list.** `contract.md` lists PATH, HOME, USER, LANG, TERM, SHELL, TMPDIR. The code
  also passes LOGNAME, `MUSTER_HOOK_TOKEN` and `MUSTER_SESSION`, and sets TERM itself.
- **Own session worktree.** `contract.md` puts worktrees at `worktrees/{task}`. An own session
  stays in `worktrees/own-<hex>` after its branch is renamed. It gets no preamble, and its
  start does not fetch.
- **Status words in the tab.** The tab shows "starting", "working", "needs you", "idle",
  "stopping" and "paused by you". The Vocabulary allows only Needs you, Failed, Working, Ready,
  Asleep and Offline.
- **Scope.** Only `Folder`. A computer-wide worker (ADR-014) does not exist.
- **Pause** stops the agent's process group only. Tool shells run in their own groups (SP-2) and
  keep running while paused. The worker has no sleep detection; pausing after sleep is not in
  this crate.
- **Approval after the hook timeout.** After 600 s the hook exits; a later website answer goes
  to a closed connection. SP-2's fallback (type `1` or Esc into the pty) is not built. An
  interrupt line in the transcript is not read; Esc in the tab is caught only by the
  `user-rejected` line or the next prompt.
- **Typing from two places** (ADR-016 open item): the tab always types into the shown session,
  and website control and attach control can type at the same time. Resize is last one wins.
- **Website Take control** is not checked by the worker: it types every `Input` frame. The broker
  enforces it.
- **Clean-up.** Worktrees, branches and `.muster/sessions/<session>/` are never removed.
- **`MUSTER_AGENT_CMD`** replaces `claude` in the product binary too, not only in tests.
- **Codex** is not supported. More than 3 slots is untested.
- **Hook socket mode** is not set explicitly; the token is the guard.

## Source map

| Entry point | Where |
|---|---|
| `muster worker` | `crates/muster/src/main.rs` calls `muster_worker::run` in `crates/worker/src/lib.rs` |
| `muster hook` | `hook_main` in `crates/worker/src/hook.rs` |
| `muster mcp --session --sock` | `serve_session` in `crates/worker/src/mcp.rs` (no logging set up) |
| `muster attach <session>` | `attach` in `crates/worker/src/attach.rs` |
| Broker frames | `on_broker` in `crates/worker/src/lib.rs` |
| Tab keys | `on_keys` in `crates/worker/src/lib.rs`, `Tab` in `crates/worker/src/tab.rs` |
| Session start and actor | `start`, `prepare`, `Actor` in `crates/worker/src/session.rs` |
| Handshake and reconnect | `run_connection`, `connect_once`, `backoff` in `crates/worker/src/conn.rs` |
| Frame types | `BrokerMsg`, `WorkerMsg`, `StartSession` in `crates/proto/src/worker.rs` |
| Test binary | `crates/worker/src/bin/muster-worker.rs` |
