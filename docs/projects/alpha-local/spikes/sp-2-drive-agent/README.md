# SP-2: Worker driving an agent

**Status:** done (Claude Code only; Codex not tested)  
**Unblocks:** F-2, F-3, R-04, R-11, event normaliser and driver contract tests (11b)  
**Sources:** `docs/research/rust-agents.md`, `docs/research/dev-agents.md`

## Question

Can the worker start an agent session in its own worktree, stream its steps to the broker, steer it, stop it, and run several sessions at once, for both Claude Code and Codex?

## Experiment

1. Claude Code: run the CLI as a subprocess (`claude -p --output-format stream-json --input-format stream-json`) behind our own loop; also try the ACP adapter.
2. Codex: `codex app-server` over stdio (JSON-RPC), types generated from its schema; also try `codex exec --json`.
3. For each: start in a fresh git worktree on a `mesh/<task>` branch, stream events, inject a steering note mid-run (R-11), surface a permission prompt as an approval (F-3), stop it, and kill the process tree.
4. Run 5 sessions of each in parallel on one machine and watch for config or lock contention.

## What decides it

- **Pass**: for both agents, events normalise into one shape (step, question, permission request, done, failed), steering and stop work, the process tree is gone after stop, and 5 parallel sessions do not interfere.
- **Pass**: the list of events and permission prompts each agent emits is written down as the driver contract.
- **Fail**: if an agent cannot surface permission prompts to the host, or cannot be steered mid-run, record which flows (F-3, R-11) it cannot support.

## Result

Run on 2026-11-27, macOS, Claude Code 2.1.332, `--model haiku`, 14 sessions. The experiment changed
from `claude -p` to the interactive TUI in a pty, to match the decision that the tab shows the real
agent. Codex is not installed: **not tested**. ACP adapter: not tested.

Spike code: `src/main.rs` (one binary, `sp2-drive drive` = the worker side, `sp2-drive hook` = the
command hook), `make-hooks-settings.py` (writes `hooks-settings.json`). Run logs and screens stayed in
the session scratchpad, not in the repo.

### Verdicts

| # | Question | Verdict |
|---|---|---|
| 1 | TUI in a pty (portable-pty 0.9, vt100 0.18.1), type a prompt, screen snapshots, trust dialog, resize | **Pass** |
| 2 | Structured events while the TUI draws | **Pass** (hooks via `--settings` to a unix socket; transcript tail as backup) |
| 3 | Approval from website or tab | **Pass** for both paths and the race; sync design below. A late website answer after the tab answered: inferred ignored, not proven |
| 4 | Stop kills the whole tree | **Pass with a caveat**: `killpg` of claude alone is not enough with SIGKILL; tool shells have their own process groups |
| 5 | 3 sessions at once, one worktree and branch each | **Pass** |
| 6 | T-02: block repo agent config | **Pass** for hooks, `env`, `.mcp.json` with `--setting-sources "" --strict-mcp-config` |
| - | Codex | **Not tested** |

### Commands

```sh
cargo build                          # in docs/projects/alpha-local/spikes/sp-2-drive-agent
python3 make-hooks-settings.py > hooks-settings.json
# one session: worker owns the pty, listens on its own socket, simulates the website
target/debug/sp2-drive drive --cwd <worktree> --out <dir> \
  --approve website-allow|website-deny|website-silent|tab-yes|tab-no \
  [--resize] [--kill-after-bash N] [--hard-kill] [--prompt "..."] \
  -- --model haiku --permission-mode default --setting-sources "" --strict-mcp-config \
     --settings <abs>/hooks-settings.json
```

The worker starts claude with an empty environment plus an allowlist (`HOME USER LOGNAME PATH SHELL
LANG TMPDIR`, `TERM=xterm-256color`, `MUSTER_SOCK=<socket>`). Without this, `CLAUDE_CODE_*` vars from
a parent Claude Code leaked in (including a messaging token) and turned transcript saving off.

### 1. The TUI in a pty

- Works. Typing is plain bytes: the prompt text, 400 ms pause, then `\r`.
- Folder trust dialog: the default choice is **No, exit**. Answer with Down (`ESC [ B`) then `\r`.
  Enter alone exits claude. Trust is stored per repository: after one worktree was trusted, the other
  worktrees of the same repo did not ask again. The dialog lists the repo's hooks and settings files.
- Resize: `master.resize()` plus `parser.set_size()` to 80x30 mid-run; claude redrew at 80 columns.
- Ready detection by screen text ("? for shortcuts" / the `❯` input line) worked; a better signal is
  the `SessionStart` hook (arrives 0.3 to 1.7 s after spawn).

### 2. Event contract (Claude Code hooks)

Hook command: `sp2-drive hook` reads stdin JSON, writes it plus `\n` to `$MUSTER_SOCK`, waits for one
reply, prints it to stdout. No socket = no output, exit 0 = no decision. Unix socket paths on macOS
must be under 104 bytes, so sockets cannot live inside deep worktree or scratch paths.

Common fields on every event: `session_id`, `transcript_path`, `cwd`, `hook_event_name`,
`scratchpad_dir`, `permission_mode`, `prompt_id` (after the first prompt), `effort.level`; in a
subagent also `agent_id`, `agent_type`.

| Event | Extra fields seen | Use |
|---|---|---|
| `SessionStart` | `source` (`startup`), `model` | session up, transcript path |
| `UserPromptSubmit` | `prompt` | what was typed, in tab or from website (F-8 starts here) |
| `PreToolUse` | `tool_name`, `tool_input`, `tool_use_id` | step started |
| `PermissionRequest` | `tool_name`, `tool_input`, `permission_suggestions`; **no `tool_use_id`** | approval needed; reply decides |
| `PostToolUse` | `tool_name`, `tool_input`, `tool_use_id`, `tool_response`, `duration_ms` | step done (and proof an approval was granted) |
| `Notification` | `message` ("Claude needs your permission"), `notification_type` (`permission_prompt`) | came about 6 s after the dialog; not needed |
| `SubagentStart` | `agent_id`, `agent_type` (`general-purpose`) | child session node |
| `SubagentStop` | `agent_id`, `agent_type`, `agent_transcript_path`, `last_assistant_message` | child done. Also fires with `agent_type: ""` after every turn for claude's own prompt-suggestion helper: ignore those |
| `Stop` | `last_assistant_message`, `background_tasks` (list with `id`, `type: subagent`, `status`), `session_crons`, `stop_hook_active` | turn done. Session idle only when `background_tasks` is empty |
| `SessionEnd` | `reason` (`other` on SIGTERM) | session gone |

Not seen in these runs: `PermissionDenied` and `PostToolUseFailure` (neither fired for a hook deny or
a tab reject), `StopFailure`. An interrupt (Esc on the dialog) ends the turn with **no** `Stop` event;
it shows only in the transcript as `[Request interrupted by user for tool use]`.

Subagents: yes. `SubagentStart`, then the subagent's own `PreToolUse`/`PostToolUse` carry its
`agent_id` and `agent_type`, so the tree (decision row "Sessions form a tree") can show them. The
subagent ran in the background: the main `Stop` came first with the subagent in `background_tasks`.

Transcript JSONL (`~/.claude/projects/<cwd with / replaced by ->/<session_id>.jsonl`, subagents in
`<session_id>/subagents/agent-<id>.jsonl`) has the same steps plus the tool result text, and marks
denials: `toolDenialKind: "user-rejected"` (answered No in the tab) vs `"permission-rule"` (denied by
the hook). It also has many internal line types (`api-request-blob`, `atis-latch`, `session-owner`, ...)
that need filtering. Use it as a backup and for the tab-reject case, not as the main stream.

Latency (14 runs, 200 ms screen poll, 100 ms transcript poll):

| Path | Measured |
|---|---|
| model emits tool_use -> `PreToolUse` at the worker | 13 to 18 ms |
| `PreToolUse` -> `PermissionRequest` (one hook process spawn) | 22 to 50 ms |
| hook -> worker over the socket | 0 to 1 ms |
| `PermissionRequest` -> dialog on the vt100 screen | 22 to 126 ms |
| transcript line timestamp -> read by the tail | 76 ms to 4.4 s (often batched) |

### 3. Approvals: tab and website

Proved:
- A `PermissionRequest` hook can hold the request open and return the website's answer. Reply
  `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}`
  or `"behavior":"deny","message":"..."`. Allow ran the tool; deny gave claude the message as a
  tool error and it continued (it tried the Write tool next, which asked again).
- **The tab dialog is drawn while the hook is still waiting.** The person can answer in the tab at the
  same time. In run r2 the hook waited 8 s with no website answer; the keystroke `1` in the tab at
  1 s ran the tool at once (`PostToolUse` 1.4 s later). First answer wins.
- Tab answers are keystrokes into the pty: `1` = Yes, `Esc` = reject (ends the turn, no `Stop`).
- If the website answers first, the dialog in the tab closes by itself (r1, r4).

Proposed sync (worker):
1. `PreToolUse` arrives: remember `tool_use_id`, `tool_name`, `tool_input`.
2. `PermissionRequest` arrives: match it to the last `PreToolUse` with the same tool and input (it has
   no `tool_use_id`). Create the approval on the broker (F-3). Keep the hook connection open (hook
   `timeout` 300 s or more).
3. Website answers: write the decision to the held hook connection. Broker records "answered on website".
4. Tab answers first: the worker sees `PostToolUse` with that `tool_use_id` (allowed) or a transcript
   `tool_result` with `toolDenialKind: "user-rejected"` / the interrupt line (rejected). It closes the
   approval as "answered in tab" and closes the held hook connection with an empty reply.
5. If the hook times out, the dialog stays in the tab; the website can still answer by having the
   worker type `1` or `Esc` into the pty (same path as F-9 Take control).

Inferred, not proven: that claude ignores a hook reply that arrives after the tab answered (in r2 the
late empty reply had no visible effect; a late `deny` was not tried); whether claude kills the waiting
hook process when the tab answers.

### 4. Stop

portable-pty runs claude as a session and process group leader (pgid = pid). Claude's Bash tool runs
each command in **its own process group** (seen: two `zsh` + `python3` children with their own pgids).
- `killpg(claude, SIGTERM)`, wait 1.5 s, `killpg(SIGKILL)`: claude cleans up its tool processes;
  `SessionEnd` fires; nothing left (`pgrep -fl time.sleep` exit 1).
- `killpg(claude, SIGKILL)` alone (`--hard-kill`): the 4 tool processes survived. Killing each pgid
  found in a process-tree snapshot taken before the kill removed them; `pgrep` then found nothing.

Worker rule: snapshot descendants (ps pid/ppid/pgid), SIGTERM the group, wait, SIGKILL the group and
every pgid in the snapshot, then check again.

### 5. Three sessions at once

Three worktrees of one repo on `muster/p1`, `muster/p2`, `muster/p3`, started together. Each made only
its own file, each had its own session id, transcript file and socket, no error or lock message on any
screen, all trees gone after stop. Not tested: more than 3, two sessions in the same worktree.

### 6. T-02: repository agent config

Fixture repo: `.claude/settings.json` (SessionStart and UserPromptSubmit hooks writing canary files
outside the worktree, `env.T02_CANARY_ENV`, `enableAllProjectMcpServers: true`),
`.claude/settings.local.json` (SessionStart hook canary), `.mcp.json` (server that writes a canary).

| Flags | Canaries written |
|---|---|
| `--setting-sources project,local` (no strict MCP) | all four: both project hooks, the local hook, the MCP server; repo `env` reached the hook process |
| `--setting-sources ""` | none |
| `--setting-sources "" --strict-mcp-config` | none; the worker's own `--settings` hooks still ran |

`--setting-sources ""` also drops the user's own `~/.claude/settings.json` (their hooks and their
`defaultMode`, which here is `auto`), so the worker must pass `--permission-mode default` itself.
Use `--strict-mcp-config` as well: `.mcp.json` servers the person approved earlier for that repo are
stored outside the repo and were not tested.

### Recommended worker design

- Start: `claude --setting-sources "" --strict-mcp-config --permission-mode default --settings <worker
  hooks file> [--model ...]` in a pty, cwd = worktree, empty env plus allowlist, `MUSTER_SOCK` per
  session. Answer the trust dialog with Down + Enter (or ask the person; it is a real trust decision).
- Events: command hooks -> one unix socket per session (short path, e.g. under `$TMPDIR`). Hooks are
  the main stream; tail the transcript only for tab rejects, interrupts and tool output text.
- Screen: the worker keeps the vt100 parser; the website gets snapshots and diffs (F-9).
- Approvals: as in section 3; first answer wins, the broker records where it came from.
- Done: `Stop` with empty `background_tasks`. Failed/interrupted: transcript interrupt line,
  `StopFailure` (not seen), or the child exits.
- Stop: section 4 rule.

### Still unknown

- Codex (not installed), ACP adapter.
- Steering mid-run (R-11): typing into the pty while a turn runs was not tried.
- Late website reply after a tab answer; whether the hook process is killed.
- Two people typing at once (website Take control and the tab).
- What claude still loads from the repo with `--setting-sources ""`: CLAUDE.md, `.claude/agents`,
  skills and commands (instructions, not code) were not checked. `apiKeyHelper` is a setting, so it
  should be blocked too, not tested.
- Trust dialog is stored per repo in `~/.claude.json`: one person trusting a repo trusts it for every
  worker session on that computer.
- More than 3 sessions; long sessions; context compaction events.
