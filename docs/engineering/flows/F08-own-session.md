# F08 Own session

In a worker's tab the person starts an agent and types to it, with no communicator. The session
stays local until the agent first changes a file. Then the worker tells the broker, which makes
a task of kind own session with its own branch, records the paths it owns, and gives the worker a
Git address. From there it ends like any task: a push through the Git proxy and a pull request.

**Starts when:** the person presses `n` in the tab's status view (`on_keys`,
`crates/worker/src/lib.rs`).

```mermaid
sequenceDiagram
    participant P as Person in the tab
    participant W as Worker (lib.rs, tab.rs)
    participant S as Session actor
    participant A as Agent (claude)
    participant Rel as Broker relay
    participant G as Git proxy
    P->>W: n
    W->>S: spawn_session (no task, no git_url)
    S->>A: worktree own-<id> on muster/tmp-<id>
    P->>A: types a prompt (Cmd::Input)
    A-->>S: PostToolUse with an edited path
    S->>Rel: OwnSession {session, title, paths}
    Rel->>Rel: own_session: task, session, secret
    Rel->>S: OwnSessionTask {task}, OwnSessionGit {git_url}
    S->>S: git branch -m muster/<task>
    A-->>S: more edits
    S->>Rel: OwnedPaths {paths}
    A-->>S: Stop hook (idle)
    S->>G: push muster/<task>
    S->>Rel: Pushed, then the pull request opens (F02)
```

## Steps

1. In the status view, `n` starts a session with no task, title "Own session", no prompt and no
   Git address, if a slot is free. `Tab::show` attaches the tab to it. Keys typed now go to its
   pty as `Cmd::Input`; Ctrl-] (`SWITCH_KEY`, `crates/worker/src/tab.rs`) cycles the views.
2. `prepare` in `crates/worker/src/session.rs` needs the worker's clone to exist already ("no
   repository yet: this worker gets its clone with its first task"). It adds a worktree
   `own-<id>` on branch `muster/tmp-<id>` from `origin/<main or master>` (`git::default_base`).
   The login is always the worker's own (F05 stage 1).
3. The session is not yet visible: the worker sends no `SessionStarted`, no screen frames, and
   no `PermissionAsk`. A permission prompt is answered only in the tab's own dialog (F03). The
   first `UserPromptSubmit` sets the title from the first line of the prompt.
4. On each `PostToolUse`, `Actor::track_paths` reads the edited paths (`events::edited_paths`,
   `crates/worker/src/events.rs`) relative to the worktree. The first new path makes the session
   visible, adds it to the sessions re-bound after a reconnect, and sends `OwnSession`.
5. The broker's `handle_frame` (`crates/broker/src/relay.rs`) accepts `OwnSession` only for a new
   id of the form `s-` plus up to 32 letters or digits that is not already a session, task, worker
   id or worker name (`own_session_id_ok`).
6. `Broker::own_session` checks the paths (`checked_paths`: normalized, inside the repository, no
   overlap with a running task), creates a Working task of kind `OwnSession` with branch
   `muster/<task>` and the paths, a Working session bound to this connection, and a Git secret.
   It sends `OwnSessionTask`, then `OwnSessionGit`, then delivers queued messages.
7. The worker renames the branch (`git branch -m muster/<task>`) on `Cmd::OwnTask` and stores the
   Git address on `Cmd::OwnGit`.
8. Later edits send `OwnedPaths`. The broker adds them only for an own session that has not
   ended, with the same checks; a planned task keeps the paths the person approved.
9. On an idle `Stop` hook, `Actor::finish` commits and pushes as in F02 step 10. Before the Git
   address arrives, the work is committed locally with the notice "No push address for this
   session yet; the work is committed locally." The broker opens the pull request on `Pushed`.

## Audit

- `task.own_session` (actor the worker id, target the task).
- `frame.dropped`, rule `session-binding`: a bad own-session id, paths that overlap a running
  task, or `OwnedPaths` for a planned task.
- Then the F02 lines: `git.push.allowed` or `git.push.refused`, `pull_request.open`, `session.end`.

## Failure cases

- No clone yet: the tab notes "Could not start a session: no repository yet: ...".
- All slots in use: the tab notes "This worker already runs 3 sessions."
- The first edit touches a path a running task owns: the frame is dropped and audited, and the
  session stays unknown to the broker. The worker has already marked it visible, so its later
  frames are dropped too.
- A peer `send` before the first edit: "This session is not known to the broker yet; change a
  file first."
- Retry is refused for an own session: 409 "A session started in the worker's tab cannot be
  retried here".

## Differs from the spec

- Spec step 1 also covers typing into any agent in a tab. Built: the tab sends keys to whichever
  session it shows, a planned task's session included, with no Take control step (only the
  website and `muster attach` need it, F09).
- Spec step 2: the worker creates the task. Built: the worker reports the session and its paths;
  the broker creates the task and picks the id. The session id is chosen by the worker and only
  validated (`docs/projects/alpha-local/status.md`, known limits).
- Spec step 3: cost and tokens count. Built: no cost or token counting exists.
- The decision row on the session tree asks that what the person types directly is reported up
  to the communicator. Built: the communicator hears only when the task becomes Ready, Failed or
  Merged (`note_task`, `crates/broker/src/communicator.rs`).

## Tests

- `crates/worker/tests/worker.rs`: `tab_own_session_becomes_a_task`.
- `crates/broker/tests/git_e2e.rs`: `an_own_session_gets_a_git_address_for_its_branch`.
- `crates/broker/tests/review_auth.rs`: `own_session_id_shadows_another_workers_task_id`,
  `owned_paths_frame_widens_a_planned_task`.
- No end-to-end step covers it.
