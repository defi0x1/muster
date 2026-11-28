# F07 Remote terminal

Not built. The spec designs a real shell on a worker, opened from the website through the relay,
turned on per worker, confirmed with a passkey, recorded in the audit log, and ending after 15
minutes (F-7, R-08). No code in this repository opens a shell for the person.

**Starts when:** nothing starts it. There is no route, frame or setting for it.

```mermaid
sequenceDiagram
    participant B as Browser
    participant Rel as Broker relay
    participant W as Worker
    participant A as Agent pty
    Note over B,W: No shell frames exist. What the relay carries instead:
    B->>Rel: WS /api/sessions/{id}/screen (after Take control)
    Rel->>W: Input {session, data}
    W->>A: bytes typed into the agent's pty
```

## What was checked

1. `crates/proto/src/worker.rs`: `BrokerMsg` and `WorkerMsg` have no frame to open, feed or close
   a shell. The only typed bytes are `BrokerMsg::Input`, which goes to an agent session's pty.
2. `crates/broker/src/api.rs` (`router`): no route for remote access or a terminal. The terminal
   on the website is the session's Screen (`/api/sessions/{id}/screen`).
3. `crates/worker/src/`: the worker starts only the agent command (`claude`, or
   `MUSTER_AGENT_CMD` in tests) in a pty (`prepare` in `crates/worker/src/session.rs`). It never
   starts the person's shell.
4. No passkey code exists anywhere (the passkey row in the Decisions table is Recommended).

## What exists instead

- **Take control on the website** (F09): after a confirmation, the person's keys from the
  Screen view reach the agent's pty as `Input` frames. This types to the agent, not to a shell.
  Audit: `session.control.take`, `session.control.release`.
- **`muster attach <session>`** (F09): on the worker's own computer, a terminal shows a session's
  live screen through the worker's local socket, and can take control.
- **The worker's tab** (F08): the person types straight into the agent running there.

In all three, a shell command runs only if the agent runs it, under the session's permission
rules and approvals (F03).

## Audit

None for a remote terminal. The control lines above are the nearest.

## Failure cases

Not applicable.

## Differs from the spec

- Spec step 1: the person turns on remote access for a worker, with a passkey, for 15 minutes.
  Built: nothing.
- Spec step 2: the worker opens a shell, and keystrokes and output go through the relay and are
  recorded. Built: nothing. The relay carries only agent sessions' screens and input.
- R-08 (off by default, passkey, recorded, 15 minutes) is not built.
- The Alpha local test script in the spec does not ask for a remote terminal, and its "In" list
  does not name one, so its absence does not block the first build.

## Tests

None. The nearest tests are those of F09: `screen_is_relayed_and_input_needs_control` in
`crates/broker/tests/api.rs` and `attach_watches_and_types_only_after_taking_control` in
`crates/worker/tests/worker.rs`.
