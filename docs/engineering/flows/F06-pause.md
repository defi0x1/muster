# F06 Pause and resume

The spec's flow is sleep and wake: a worker closes its lid, its sessions pause, and they resume
when it wakes. What is built is a pause by the person: Pause on a working task stops the agent's
process group with SIGSTOP, and Resume continues it with SIGCONT. A pause by the person holds
across a reconnect. A dropped connection only changes what the website shows; it does not stop
any process on the worker.

**Starts when:** the person clicks Pause on a Working or Needs you task (`web/src/ui/Task.tsx`).

```mermaid
sequenceDiagram
    participant B as Browser
    participant API as Broker API
    participant W as Worker
    participant S as Session actor
    participant A as Agent process group
    B->>API: POST /api/tasks/{id}/pause
    API->>W: Pause {session}
    W->>S: Cmd::Pause(true)
    S->>A: SIGSTOP (pause_group)
    API-->>B: Live::Task (Paused)
    B->>API: POST /api/tasks/{id}/resume
    API->>W: Resume {session}
    W->>S: Cmd::Pause(false)
    S->>A: SIGCONT
    API-->>B: Live::Task (Working or Needs you)
```

## Steps

1. `task_pause` in `crates/broker/src/api.rs` calls `pause_or_resume`. The task must be Working
   or Needs you, and at least one of its sessions must be bound to a live connection.
2. The broker adds the task to `state.paused_by_person`, sets it Paused, sends `Pause` to every
   bound session of the task, saves the task and publishes it.
3. The worker's `on_broker` (`crates/worker/src/lib.rs`) routes `Pause` to `Cmd::Pause(true)`.
   The actor calls `os::pause_group` (`crates/worker/src/os.rs`), which sends SIGSTOP to the
   agent's process group, and the tab line reads "paused by you".
4. The website shows the banner "You paused this task" and the status Asleep with the detail
   "paused by you" (`taskStatus`, `taskDetail` in `web/src/status.ts`).
5. Resume: `task_resume` needs the task Paused and in `paused_by_person`. It removes it, sets the
   task Needs you if an approval is still open, else Working, and sends `Resume`. The worker
   sends SIGCONT.
6. Reconnect while paused: `session_started` in `crates/broker/src/relay.rs` re-binds the session
   but leaves the task Paused, and `set_live_status` ignores Working and Needs you reports for it.
   Only Resume ends the pause.
7. Stop on a paused task: `task_stop` removes it from `paused_by_person`. `os::kill_tree` sends
   SIGTERM then SIGCONT to the group, so it ends without waiting for SIGKILL.

## What happens when a worker drops (the built part of sleep)

- `unbind_connection` in `crates/broker/src/registry.rs` sets the worker Offline, and its Working
  and Needs you tasks Paused. The website shows such a task as Asleep with the detail "paused,
  will resume", next to its worker shown Offline.
- On the worker, nothing pauses. The agents keep running. `run_connection` in
  `crates/worker/src/conn.rs` keeps their frames (screen output is dropped) and retries the
  connection with backoff up to 8 s.
- On reconnect the worker sends `SessionStarted` for each running session, then the kept frames.
  `session_started` sets each task Working again (unless the person paused it) and delivers
  queued messages for that session (F04).
- If the worker is away more than 60 s, its leases are revoked (F05). Its Git secrets do not
  work while it is away (`git_binding` in `crates/broker/src/git.rs`).

## Audit

- `task.pause`, `task.resume` (actor `You`).
- `worker.disconnect`, `worker.connect`, `session.bind` around a reconnect.

## Failure cases

- Pause on a task that is not Working or Needs you: 409 "Only a working task can be paused".
- The worker is not connected: 409 "The task's worker is not connected". The website hides Pause
  when the worker is away.
- Resume on a task paused by a disconnect: 409 "Only a task you paused can be resumed; a task
  paused by sleep resumes when its worker wakes".
- A process that left the agent's group (setsid, a daemon) keeps running while paused. Stop finds
  it by its `MUSTER_SESSION` tag.
- Deciding an approval on the website while the task is paused: `approval_decide` sets the task
  Working, though the agent is still stopped and the task stays in `paused_by_person`. Resume then
  answers 409; Pause again, then Resume, recovers it.

## Differs from the spec

- Spec step 1: a closed lid shows the worker Asleep. Built: the broker never sets a worker Asleep
  (`WorkerState::Asleep` exists in `crates/proto/src/api.rs` but nothing sets it); any dropped
  connection shows Offline. There is no sleep detection.
- Spec step 2: the sessions pause. Built: the broker marks the tasks Paused, but the agents on the
  worker keep running.
- Spec step 3: on wake it resumes the sessions and delivers queued messages. Built: re-binding
  resumes the display; queued messages go only to a session that binds (F04).
- Pause by the person is not in the spec's flows; the prototype has Pause and Resume.

## Tests

- `crates/broker/tests/api.rs`: `pause_holds_across_a_reconnect_until_resume`.
- `crates/worker/tests/worker.rs`: `pause_stops_the_agent_group_and_stop_still_works` (checks the
  agent is in `ps` state T, then continues).
- `crates/broker/tests/session_binding.rs`: `after_reconnect_old_sessions_need_a_rebind`.
- `crates/worker/tests/worker.rs`: `reconnects_after_broker_restart_and_rebinds_sessions`.
- `cargo xtask e2e` step 11b: pause and resume a task from the website.
