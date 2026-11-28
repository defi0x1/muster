# F02 Task dispatch

The person asks the communicator for work. The communicator proposes a plan through its MCP
tools, broker code checks it, and the person approves it. Each task becomes a session on its
worker, in its own worktree on branch `muster/<task>`. When the agent goes idle, the worker
commits and pushes through the Git proxy, and the broker opens the pull request. The person
merges. A failed or stopped task can be retried as a new attempt.

**Starts when:** the person sends a chat line with no `@` (`POST /api/say`).

```mermaid
sequenceDiagram
    participant B as Browser
    participant API as Broker API
    participant C as Communicator (claude -p)
    participant Rel as Broker relay
    participant W as Worker
    participant A as Agent (claude in a pty)
    participant G as Git proxy
    participant F as Forge
    B->>API: POST /api/say {text}
    API->>C: hear("You", text), one turn
    C->>API: POST /api/c/plans (propose_plan)
    API-->>B: Live::Plan (Proposed)
    B->>API: POST /api/plans/{id}/approve
    API->>Rel: add_task per task, start_queued
    Rel->>W: StartSession {task, git_url, base, prompt, owned_paths}
    W->>G: fetch through /git/{secret}/repo.git
    W->>A: worktree, settings, pty
    W->>Rel: SessionStarted, then Event frames
    A-->>W: Stop hook (idle)
    W->>G: git push HEAD:refs/heads/muster/<task>
    G->>F: forward the checked push
    W->>Rel: Pushed {head, summary}
    Rel->>F: open_pull_request
    Rel-->>B: Live::Task (Ready, pull request)
    B->>API: POST /api/tasks/{id}/merge
    API->>F: merge
```

## Steps

1. `say` in `crates/broker/src/api.rs` sends a line with no `@` to `Target::Communicator`.
   `Broker::deliver` (`crates/broker/src/relay.rs`) stores the message and calls
   `Communicator::hear`.
2. `ClaudeCommunicator` (`crates/broker/src/communicator.rs`) queues one turn per line from the
   person. `run_turn` runs `claude -p --output-format stream-json` with `--session-id` the first
   time and `--resume` after, no built-in tools (`--tools ""`), `--permission-mode dontAsk`, and
   `muster mcp --communicator` as its only MCP server. Stream events become steps on the
   communicator session.
3. The MCP server (`crates/broker/src/mcp.rs`) calls `/api/c/*` with the communicator's bearer
   token: `c_workers` (`list_workers`), `c_tasks` (`list_tasks`), `c_plan` (`propose_plan`). The
   token works on `/api/c/*` only (`authenticate`).
4. `c_plan` resolves each worker by name or id and needs a reason. `Broker::propose_plan` checks
   that there is at least one task, each worker exists, each task owns at least one path, the
   paths normalize inside the repository, and they overlap neither each other nor a running task.
   The plan is saved as Proposed and published (`Live::Plan`). The turn's answer is posted as a
   chat line from `communicator` (`Broker::post_message`, `crates/broker/src/lib.rs`).
5. The person clicks Approve (`web/src/ui/Chat.tsx`): `POST /api/plans/{id}/approve` runs
   `decide_plan`. For each plan task, `add_task` (`relay.rs`) creates a Queued task with a fresh
   `t-` id, branch `muster/<task>` (`TaskId::branch`, `crates/proto/src/lib.rs`) and a random Git
   secret (`new_secret`).
6. `start_queued` starts each Queued task whose worker is connected and whose owned paths do not
   overlap a running task. It creates a session (Starting), sets the task Working, builds the
   prompt (worker context, then the goal), asks `lease_for` for a login (F05), and sends
   `StartSession` with `git_url` = `http://127.0.0.1:<port>/git/<secret>/repo.git` and `base`
   `main`. `prepare_git` (`crates/broker/src/git.rs`) gets the forge credential ready.
7. The worker's `on_broker` (`crates/worker/src/lib.rs`) checks its slots (3 by default) and calls
   `spawn_session`. `prepare` in `crates/worker/src/session.rs` makes the clone if needed and
   fetches every branch into `origin/*` through the proxy (`crates/worker/src/git.rs`), then
   `git::add_worktree` at `<folder>/.muster/worktrees/<task>` on `muster/<task>` from
   `origin/main`.
8. `prepare` writes `settings.json` (hooks to `muster hook --sock`, permission rules, no
   attribution) and `mcp.json` (peer tools), binds the per-session hook socket with a random
   token, and starts the agent in a pty: cwd the worktree, environment from `session_env` (an
   allowlist, empty `GH_CONFIG_DIR`), flags from `agent_args` (`--setting-sources ""`,
   `--strict-mcp-config`, `--permission-mode acceptEdits`), and the prompt after `preamble`.
9. `Actor::run` sends `SessionStarted`. The broker's `session_started` binds the session, sets it
   and the task Working, and delivers queued messages (`flush_queue`). Hook events become
   `Event` frames (`crates/worker/src/events.rs`), stored as steps and sent as `Live::Step`.
   The worker answers the folder-trust dialog itself, only for its own worktrees (`on_trust`).
10. On a `Stop` hook with no subagent running (`stop_is_idle`), `Actor::finish` calls
    `git::commit_and_push`: commit everything with the task title, then push
    `HEAD:refs/heads/<branch>` to `muster-origin`, which the environment rewrites to the secret URL.
11. The Git proxy (`crates/git-proxy/src/proxy.rs`) resolves the secret with `git_binding`: the
    task must not have ended and its worker must be connected. `check_commands`
    (`crates/git-proxy/src/policy.rs`) and the pack scan allow only `refs/heads/muster/<task>`,
    fast-forward, no delete, tag, push option or workflow change. The push goes upstream with the
    forge credential added by the proxy.
12. The worker sends `Pushed`. `Broker::pushed` calls `Forge::open_pull_request`
    (`crates/broker/src/forge/fake.rs` or `forge/github.rs`), sets the task Ready with its pull
    request, and tells the communicator (`note_task`). A later push to a task that has a pull
    request opens no new one. The session stays live.
13. The person clicks Merge: `task_merge` calls `Forge::merge`. The fake forge merges the branch
    into `main` and the task becomes Merged; its sessions end (`end_sessions` sends `Stop`), its
    leases are revoked and its secret dies (`end_git`). On GitHub the person merges on github.com
    and the task stays Ready.

## Retry

`POST /api/tasks/{id}/retry` (`task_retry`, `api.rs`) works only on a Failed or Stopped task that
is not an own session. It adds a Queued task with the same goal, plan, worker and owned paths, id
`<first attempt>-<n>` (`attempt_root`), so a new branch. The old task keeps its state. Then
`start_queued` runs as in step 6. The button reads Retry, or "Start it again" if stopped.

## Audit

`communicator.list_workers`, `communicator.list_tasks`, `communicator.propose_plan`,
`plan.propose`, `plan.refused`, `plan.approve`, `plan.reject`, `session.start`, `lease.issue`,
`session.bind`, `git.push.allowed` and `git.push.refused` (with the rule, for example
`git.own-branch`, `git.no-force-push`, `git.no-workflows`), `git.credential.failed`,
`pull_request.open`, `pull_request.update`, `pull_request.failed`, `pull_request.refused` (rule
`task.ended`), `session.end` (detail `task=... approvals=...`), `task.merge`,
`task.merge.on_forge`, `git.secret.end`, `lease.revoke`, `task.retry` (detail `new=<id>`).

## Failure cases

- An invalid plan: `c_plan` answers 400 with the reason, which the communicator reads and can fix.
- A plan decided twice: 409 "The plan was already decided".
- The worker is offline or the paths are busy: the task stays Queued ("waiting for a free worker").
- Slots full: a notice "This worker already runs 3 sessions." and the task Failed.
- The worktree or pty cannot start: a notice "Could not start: ..." and the task Failed.
- The push is refused: a step "Push refused: <git's message>". The task stays Working.
- The agent exits on its own with no pull request, or with an error: the task is Failed.
- The forge cannot open the pull request: `pull_request.failed`, the task stays Working. A merge
  conflict on the fake forge: 409 with the conflict.

## Differs from the spec

- Spec step 2: tasks carry labels and the router picks a worker. Built: no labels; the
  communicator names a worker and broker code checks only that it exists.
- Spec step 3: a vault lease per task. Built: a lease only when the vault has a token (F05).
- Spec step 5: the push happens "when the check passes". Built: no check step; the worker pushes
  after every idle turn that made a commit. The Details tab says there is no check.
- The session does not end at the pull request; it ends on merge, stop or tab close (F10). The
  base is always `main` (`start_queued`).

## Tests

- `crates/broker/tests/git_e2e.rs`: `a_task_runs_to_a_merged_pull_request`,
  `a_secret_works_only_while_its_worker_is_connected`, `ready_and_merged_survive_a_later_session_end`.
- `crates/broker/tests/communicator.rs`: `a_valid_plan_shows_as_proposed`,
  `an_invalid_plan_is_refused_with_a_reason`, `a_chat_line_produces_steps_and_a_reply`.
- `crates/broker/tests/api.rs`: `retry_starts_a_failed_task_again_on_a_new_branch`.
- `crates/worker/tests/worker.rs`: `website_approval_events_commit_and_push`,
  `refused_push_is_a_notice_and_slots_are_capped`, `other_task_branches_are_fetched_at_start_and_on_a_message`,
  `auto_commit_has_the_owner_identity_and_no_trailer`.
- `crates/git-proxy/tests/push.rs`: `refuses_main`, `refuses_other_task_branch`,
  `refuses_force_push`, `refuses_workflow_change` and the rest of the ref policy.
- `cargo xtask e2e` steps 5, 6, 8, 10, 12 and 12b (`web/e2e/owner.e2e.ts`).
