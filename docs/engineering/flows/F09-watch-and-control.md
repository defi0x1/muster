# F09 Watch and take control

The person watches a session's live screen on the website, or from a terminal on the worker's
computer with `muster attach <session>`. Watching sends no keys. Typing needs Take control and a
confirmation, and taking and giving back control are recorded. The worker keeps the screen in a
vt100 parser, sends a snapshot when a view opens, then the live pty bytes.

**Starts when:** the person opens a session's Screen tab on a task (`web/src/ui/Task.tsx`,
`web/src/ui/Screen.tsx`), or runs `muster attach <session>` (`crates/muster/src/main.rs`).

```mermaid
sequenceDiagram
    participant B as Browser (xterm.js)
    participant Rel as Broker relay
    participant W as Worker session actor
    participant A as Agent pty
    participant T as muster attach
    B->>Rel: WS /api/sessions/{id}/screen
    Rel->>W: Snapshot {session}
    W->>Rel: Screen {session, data} (snapshot, then live chunks)
    Rel-->>B: binary pty bytes
    B->>Rel: POST /api/sessions/{id}/control {take: true}
    B->>Rel: binary keys
    Rel->>W: Input {session, data}
    W->>A: bytes into the pty
    T->>W: ~/.muster/attach/<pid>.sock {"session"}
    W-->>T: snapshot, then live bytes
    T->>W: {"take": true}, {"keys"}
    W->>Rel: AttachControl {session, taken}
```

## Website: watch

1. `Screen` opens a WebSocket to `/api/sessions/{id}/screen`. `screen_ws` in
   `crates/broker/src/relay.rs` checks the `Origin` (403) and that the session exists (404), and
   subscribes to the session's broadcast channel.
2. `run_screen` sends `Snapshot` to the worker. The actor's `Cmd::Snapshot`
   (`crates/worker/src/session.rs`) sends the vt100 screen state as `Screen` frames of at most
   8 KB (`send_screen`). From then on `read_pty` sends every pty chunk as `Screen` frames.
3. `handle_frame` checks the chunk (base64, at most `MAX_SCREEN_CHUNK`) and puts it on the
   broadcast channel; `run_screen` writes it to the browser as binary. Nothing is stored. If the
   browser falls behind (`RecvError::Lagged`), the broker asks for a fresh `Snapshot`.
4. Steps come separately: `Live::Step` over SSE (`/api/live`) and `GET /api/sessions/{id}/steps`
   (the last 500, in memory).
5. If the worker is Asleep or Offline, `Task.tsx` shows the state and not the Screen.

## Website: take control

1. Take control asks for a confirmation, then `POST /api/sessions/{id}/control` `{take: true}`
   (`session_control`, `crates/broker/src/api.rs`) sets `controlled` and publishes the session.
   The view shows "You are in control" and enables typing.
2. Keys go up the same WebSocket as binary. `screen_input` forwards them as `Input` frames only
   while the session is controlled and the caller is the person (`policy::api`, `Action::Control`).
3. The worker's `Cmd::Input` writes the bytes to the pty. Give back sends `{take: false}`.

## `muster attach`

1. Each worker listens on `~/.muster/attach/<pid>.sock` (folder 0700, socket 0600) (`serve`,
   `crates/worker/src/attach.rs`). `connect` tries each socket with `{"session": "s-..."}` until
   one answers `{"ok": true}`; then the worker sends the screen and the live bytes.
2. Ctrl-] opens a menu: `d` detaches, `c` takes control after a confirmation, or gives it back.
   The client sends `{"take": true|false}`. Keys (`{"keys": "<base64>"}`) reach the pty only while
   taken. Closing the client gives control back.
3. A change of control sends `AttachControl {session, taken}` to the broker, which sets
   `controlled` and publishes the session, so the website shows it as controlled.

## Audit

- `session.control.take`, `session.control.release`: actor `You` from the website; actor the
  worker id with detail `from=attach` from `muster attach`.
- `frame.dropped`, rule `session-binding`: a screen chunk too large or not base64, or an
  `AttachControl` for a session not bound to the connection.

## Failure cases

- Take control on an ended session: 409 "The session has ended".
- The screen socket closes (worker gone, session ended): the view shows "The screen connection
  closed." with Reconnect.
- `muster attach` for a session no local worker runs: "No worker on this computer runs session
  <id>. Run `muster attach` on the computer of its worker, or watch it on the website."
- `muster attach` without a terminal: "muster attach needs a terminal".

## Differs from the spec

- Spec step 2: a short scrollback. Built: only the current vt100 screen is sent as a snapshot.
- Resize: the website's terminal is fixed at 120 by 32, and the broker never sends `Resize`; the
  pty keeps the size of the worker's tab. `BrokerMsg::Resize` exists but nothing sends it.
- Control is one flag per session, shared by the website and `muster attach`: giving back control
  in one releases it for the other, and the worker does not know about website control.
- The tab on the worker types with no Take control (F08).
- Spec step 3: a note to the agent needs no confirmation. Built as `@<session>` in the chat (F04).

## Tests

- `crates/broker/tests/api.rs`: `screen_is_relayed_and_input_needs_control`,
  `websocket_upgrades_check_origin`, `control_from_attach_is_recorded_like_the_website`.
- `crates/worker/tests/worker.rs`: `attach_watches_and_types_only_after_taking_control`.
- `cargo xtask e2e` step 11 (take control on the website, a typed line reaches the agent) and
  step 11c (`muster attach` in a pty: watch, take control, type, detach).
