# F10 Stop and offline

Not a spec flow; it is built from the test script's "close a tab: the worker shows offline and
nothing hangs" and the prototype's Stop. Stop on the website ends a task: its sessions end, the
worker kills the agent's whole process tree, its lease is revoked and its Git secret dies.
Closing a worker's tab stops every session the same way, then the connection ends and the website
shows the worker Offline.

**Starts when:** the person clicks Stop on a task, or the worker's tab closes (SIGHUP, SIGINT,
SIGTERM, or `q` or Ctrl-C in the tab's status view).

```mermaid
sequenceDiagram
    participant B as Browser
    participant API as Broker API and registry
    participant W as Worker (lib.rs)
    participant S as Session actor
    participant A as Agent process tree
    B->>API: POST /api/tasks/{id}/stop
    API->>W: Stop {session}
    W->>S: Cmd::Stop
    S->>A: SIGTERM + SIGCONT to the group, SIGKILL after 3 s
    S->>A: SIGKILL anything tagged MUSTER_SESSION
    Note over W: tab closes
    W->>S: Cmd::Stop for every session
    S->>API: SessionEnded {outcome: stopped}
    W-xAPI: WebSocket closes
    API-->>B: Live::Worker (Offline)
```

## Stop from the website

1. `task_stop` in `crates/broker/src/api.rs` sets the task Stopped and removes it from
   `paused_by_person`.
2. `end_sessions` sets each live session of the task Ended, unbinds it, clears `controlled`, and
   sends `Stop`. Because the session is unbound first, the worker's later frames for it
   (`SessionStarted`, `Pushed`, `PermissionAsk`, its `SessionEnded`) are dropped and audited.
3. `revoke_leases` (reason `task.stop`), then `end_git`: the secret is removed, the forge releases
   the task's credential (`crates/broker/src/git.rs`). `start_queued` then starts any task that
   was waiting for those paths.
4. On the worker, `Cmd::Stop` runs `Actor::stop` (`crates/worker/src/session.rs`):
   `os::kill_tree` (`crates/worker/src/os.rs`) snapshots the tree, sends SIGTERM then SIGCONT to
   the agent's group, waits up to 3 s (`STOP_GRACE`), then SIGKILLs every process group in the
   snapshot. `os::kill_tagged` then kills any process whose environment has `MUSTER_SESSION=<id>`,
   which catches double forks. If the agent's exit is never reported, the actor ends after 5 s.
5. The actor removes the hook socket and sends `SessionEnded` with `stopped`. `end_bookkeeping`
   removes it from the tab, from `muster attach` and from the sessions to re-bind.
6. A Pushed frame after Stop opens no pull request (`pull_request.refused`, rule `task.ended`).
   A stopped task can be started again as a new attempt (F02, Retry).

## Closing a worker's tab

1. `run` in `crates/worker/src/lib.rs` leaves its loop on SIGINT, SIGHUP or SIGTERM, or on `q` or
   Ctrl-C in the status view. It sends `Cmd::Stop` to every session and waits up to 10 s for
   them to end. Each stops as in step 4 above.
2. Each `SessionEnded` reaches the broker on the still-open connection. `session_ended` in
   `crates/broker/src/relay.rs` ends the session and sets the task Stopped, unless it is Ready with
   a pull request, Merged, or already ended (`settled`, `git::ended`). It revokes the session's
   lease and ends the task's Git secret.
3. The worker gives its connection 2 s to send what is left, restores the terminal and prints
   "Muster worker stopped." The attach socket is removed when the listener is dropped.
4. `unbind_connection` in `crates/broker/src/registry.rs` removes the connection, sets any task
   still Working or Needs you to Paused (nothing is reported as Failed), sets the worker Offline
   with its last seen time, and after 60 s revokes the worker's leases if it is still away.
5. Queued tasks for that worker stay Queued. Messages to it are queued (F04). Its Git secrets stop
   working while it is away (`git_binding`).

## Audit

- `task.stop` (actor `You`), `lease.revoke` (reason `task.stop`, `session.end` or `worker.gone`),
  `git.secret.end`.
- `session.end` (actor the worker id, detail `task=... approvals=...`) for each session the tab
  stopped.
- `worker.disconnect`.
- `frame.dropped`, rule `session-binding`: the worker's frames for a session the website stopped.
- `pull_request.refused`, rule `task.ended`.

## Failure cases and what the person sees

- Stop on an unknown task: 404 "No such task". The route does not check the task's status; the
  website shows Stop only on a running task.
- A tool process that ignores SIGTERM: killed by SIGKILL after 3 s.
- A worker that dies without closing its socket: the broker sees it when the socket closes; after
  Welcome it sends no pings. The worker pings every 10 s and drops a connection silent for 35 s.
- The website shows a stopped task with the Offline word and the detail "stopped by you", also
  when the stop came from closing the tab (`web/src/status.ts`).

## Differs from the spec

- No spec flow. The Alpha local pass line "closing a tab shows the worker offline and nothing
  hangs" is met.
- R-07 says a worker that leaves pauses its tasks. Closing a tab instead stops them, because the
  worker stops every session before it exits; only tasks whose `SessionEnded` did not arrive are
  left Paused.

## Tests

- `crates/worker/tests/worker.rs`: `stop_kills_the_process_tree`,
  `closing_the_tab_stops_every_session`, `pause_stops_the_agent_group_and_stop_still_works`.
- `crates/worker/tests/review.rs`: `stop_misses_a_daemonized_child` (the env-tag kill).
- `crates/broker/tests/review_auth.rs`: `stopped_task_is_revived_by_worker_frames`.
- `crates/broker/tests/git_e2e.rs`: `ready_and_merged_survive_a_later_session_end`.
- `crates/broker/tests/lease.rs`: `task_stop_revokes_and_in_flight_requests_are_bounded`.
- `cargo xtask e2e` step 13 (SIGHUP to tester's tab, the worker shows Offline), step C (quit the
  app) and step D (nothing left whose command line names the run folder) (`xtask/src/e2e.rs`).
