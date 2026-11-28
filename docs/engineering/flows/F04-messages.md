# F04 Messages: @name and peer tools

The person writes `@name text` in the chat to reach a worker or a session. A session's agent
writes to a worker, a session or the communicator with its `send` tool. In both cases the broker
sets the sender, records the message, and either delivers it to a running session or queues it.
A message to an online worker with no session starts a short task so someone can answer.

**Starts when:** the person sends a chat line that starts with `@` (`POST /api/say`), an agent
calls the `send` peer tool, or the communicator calls its `send` tool (`POST /api/c/send`).

```mermaid
sequenceDiagram
    participant B as Browser
    participant Rel as Broker relay
    participant W2 as Target worker
    participant A1 as Agent (sender)
    participant M as muster mcp --session
    participant W1 as Sender worker
    participant C as Communicator
    B->>Rel: POST /api/say "@coder text"
    Rel->>W2: Deliver {session, from "You", text}
    W2->>W2: type the text into the pty
    A1->>M: tools/call send {to, text}
    M->>W1: peer request on the session socket
    W1->>Rel: Say {session, to, text}
    Rel->>Rel: caller_name, resolve, policy::peer
    alt target is a worker or session
        Rel->>W2: Deliver {session, from "coder/t-...", text}
    else target is the communicator
        Rel->>C: hear(from, text), one shared turn
    end
```

## Steps

1. `say` in `crates/broker/src/api.rs` trims the text (at most 8 KB), splits `@name` from the
   rest, and resolves the name with `State::resolve` (`crates/broker/src/state.rs`): first
   `communicator`, then a worker id, a session id, a task id (its newest session), then a worker
   name. An id always wins over a name.
2. `Broker::deliver` in `crates/broker/src/relay.rs` finds the session: the named one, or for a
   worker its newest running session on its live connection (`State::live_session_of`). If that
   session has a sender (`State::session_tx`), it sends `Deliver`.
3. The worker's `on_broker` (`crates/worker/src/lib.rs`) turns it into `Cmd::Deliver`. The
   person's own note is typed as is; any other sender gets `[message from <from>] ` in front
   (`delivered_text`).
4. The session actor (`crates/worker/src/session.rs`) first fetches every branch into `origin/*`
   (`git::fetch_heads`), so the agent can read other tasks' work. Then it types the text into the
   pty with newlines turned into spaces, waits 400 ms and presses Enter (`type_message`). Claude
   Code queues typed input while it is busy. While an approval is open the text is held instead.
5. **Peer tool.** The agent's MCP server is `muster mcp --session --sock <sock>`
   (`crates/worker/src/mcp.rs`), with two tools: `send` and `whoami`. Each call is one request on
   the session socket with the session's token. `Actor::on_peer` reads only `to` and `text` and
   sends `Say`. A session not yet known to the broker (an own session before its first change)
   gets "This session is not known to the broker yet; change a file first."
6. `Broker::peer_say` sets the sender with `State::caller_name` (`<worker name>/<task>`, from the
   connection, never from the frame), resolves `to`, applies `policy::peer`
   (`crates/broker/src/policy.rs`, rule `peer.own-workers-open`, always allow), audits, then
   calls `deliver` as in step 2.
7. **To the communicator.** `deliver` stores the message and calls `Communicator::hear`. Lines from
   sessions share one queued turn (`add_line`, `chat_turn` in `crates/broker/src/communicator.rs`,
   at most 16 KB, each wrapped as untrusted text). The answer is posted as a chat line to the
   sender's name (`Broker::post_message`); it is not typed into the sender's session. To reach a
   session the communicator calls its own `send` tool (`c_send` in `api.rs`).
8. **Queue.** If no session took the message, it is marked queued, saved as a `Queued` record
   (`db::QUEUED`) and kept in `state.queue`. The website shows "Queued. Delivered when <name>
   wakes."
9. **Short session.** If the target is a worker that is online, has no running session and no
   Queued or Working task (`is_idle_online`), `start_message_session` adds a task titled "Message
   from <worker>", goal "A message for you follows. Act on it and reply with the send tool. This
   task owns no files.", no owned paths, and starts it (F02 step 6).
10. **Flush.** When a session binds (`session_started`, or `own_session` for F08), `flush_queue`
    sends `Deliver` for every queued message for that worker with no session named, or for that
    session, marks it delivered, and removes the record.

## Audit

- `message.send` (actor `You` or `communicator`, target the name, route `passes through`).
- `peer.say` (actor `<worker>/<task>`, route `passes through`, rule `peer.own-workers-open`).
- `peer.say`, rule `peer.unknown-target` (route `kept`): the `to` did not resolve.
- `message.deliver` (actor the sender, target the session): a queued message was delivered.
- `communicator.send` for the communicator's tool call.

## Failure cases

- `@name` matches nothing: 404 "No worker or session named <name>".
- An empty line: 400 "Nothing to send". Over 8 KB: 413 "The message is too long".
- The communicator sends to itself: 400 "You are the communicator".
- A peer `send` to an unknown name: the agent is told "Sent to <to>." but nothing is delivered;
  the audit line has rule `peer.unknown-target`.
- The target worker is offline: the message waits in the queue (also across a broker restart).

## Differs from the spec

- Spec step 2: the communicator relays `@office-pc ...`. Built: the broker relays it directly;
  the communicator only hears lines with no `@`.
- Spec step 3: "delivered when it wakes". Built: delivered when a session of that worker binds.
  A worker that comes back with no session gets no short session, so a message for it stays
  queued until some task starts there (`flush_queue` runs only in `session_started` and
  `own_session`; `run_worker` only calls `start_queued`).
- Spec step 4 and R-10: the worker's reply shows under its own name. Built: a reply comes only if
  the agent calls `send`; it then shows as a chat line from `<worker>/<task>`.
- `contract.md` says a `Deliver` is typed when the agent is idle, else queued. Built: it is typed
  at once (Claude Code queues it) and held only while an approval is open.
- R-13 asks for protected labels and read-only defaults. Built: every peer call is allowed.
- The offline queue has no limit (`docs/projects/alpha-local/status.md`, known limits).

## Tests

- `crates/broker/tests/api.rs`: `message_to_an_offline_worker_is_queued_until_it_returns`,
  `message_to_an_idle_online_worker_starts_a_short_session`,
  `peer_say_is_relayed_and_audited_with_the_rule`, `chat_without_at_goes_to_the_communicator`.
- `crates/broker/tests/communicator.rs`: `send_is_relayed_with_the_broker_set_sender`,
  `task_changes_are_coalesced_into_one_note_turn`.
- `crates/broker/tests/review_communicator.rs`: `review_a_session_can_flood_the_communicator_with_turns`.
- `crates/worker/tests/worker.rs`: `peer_tools_send_and_whoami`.
- `crates/worker/tests/review.rs`: `a_peer_message_answers_an_open_permission_dialog`.
- `cargo xtask e2e` step 9 (reviewer messages coder, two `peer.say` lines) and step 14 (`@tester`
  while offline is queued).
