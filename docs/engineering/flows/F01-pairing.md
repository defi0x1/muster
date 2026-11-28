# F01 Pairing

A worker proves on every connection that it holds its ed25519 key. The first time, the key is
unknown: the broker shows a code on the website, the worker's tab shows the same code, and
nothing is trusted until the person confirms it. After that the key is known and the worker
reconnects with no question. The worker id is bound to the WebSocket; no frame names its sender.

**Starts when:** `muster worker` runs in a folder (`crates/muster/src/main.rs`, `Command::Worker`)
and connects to `ws://127.0.0.1:7777/worker`.

```mermaid
sequenceDiagram
    participant Tab as Worker tab
    participant W as Worker (conn.rs)
    participant R as Broker registry
    participant B as Browser
    W->>R: WS /worker, Hello {public_key, name, folder, scope, agent_login}
    R->>W: Challenge {nonce}
    W->>R: Proof {signature}
    alt known key
        R->>W: Welcome {worker, name}
    else unknown key
        R-->>B: Live::Pairing {code, fingerprint}
        R->>W: PairPending {code}
        W->>Tab: "Confirm this code on the website: 123-456"
        B->>R: POST /api/pairings/{id}/confirm
        R-->>B: Live::Worker
        R->>W: Welcome {worker, name}
    end
    W->>R: SessionStarted {session} for each live session
```

## Steps

1. The worker loads or creates its key in `<folder>/.muster/worker.json`, mode 0600, and refuses
   a key file others can read (`Identity::load_or_create`, `crates/worker/src/identity.rs`).
   `run` in `crates/worker/src/lib.rs` also makes `.muster/` 0700 with a `.gitignore` of `*`.
2. `connect_once` in `crates/worker/src/conn.rs` opens the WebSocket and sends `Hello`. The name
   is the folder name unless `--name` is given. `agent_login` is always `broker_proxy`.
3. `worker_ws` in `crates/broker/src/registry.rs` refuses a browser `Origin` that is not the
   broker's own page (403), caps frames at `MAX_FRAME` (16 KB), and runs `handshake`.
4. `handshake` sends `Challenge` with a random 32-byte nonce and waits for `Proof` (30 s per
   frame). `proof_ok` checks the signature with `verify_strict`.
5. Known key (`State::worker_by_key`, `crates/broker/src/state.rs`): go to step 9.
6. Unknown key: the broker makes a `Pairing` with `pairing_code` (blake3 over the nonce and the
   key, reduced to six digits, shown as `123-456`) and `fingerprint`, stores it in
   `state.pairings`, publishes `Live::Pairing`, and sends `PairPending`. The worker's tab prints
   the code (`on_conn_event`, `crates/worker/src/lib.rs`).
7. While it waits, the broker pings every 10 s and gives up after 30 s with no frame. Any frame
   other than a ping or pong ends the wait. A `PairingGuard` removes the pairing and publishes
   `Live::PairingGone` however the wait ends.
8. The person compares the code on the Add a worker page (`web/src/ui/AddWorker.tsx`) and clicks
   "Yes, same code": `POST /api/pairings/{id}/confirm` runs `pairing_confirm` in
   `crates/broker/src/api.rs`, then `Broker::confirm_pairing`. It picks a fresh `w-` id, gives the
   worker a unique name that never looks like an id (`State::unique_worker_name`), saves the
   worker and its public key, and answers the waiting handshake.
9. `bind_connection` gives the connection a number, stores its sender in `state.conns`, unbinds
   any sessions of an older connection, sets the worker Ready, and sends `Welcome`. Then
   `start_queued` starts any task waiting for this worker (F02).
10. The worker shows "Connected as <name> (<id>)." and sends `SessionStarted` for every session it
    still runs, then the frames it kept while offline (`conn.rs`). The broker re-binds each one in
    `session_started` (`crates/broker/src/relay.rs`) only if it belongs to this worker and has not
    ended.
11. From now on every frame goes through `handle_frame`: its `session` must be bound to this
    connection (`State::bound`), or the frame is dropped.

## Audit

- `pair.pending` (actor `unknown`, target the fingerprint), `pair.confirm` (actor `You`, target
  the worker id), `pair.reject` (actor `You`).
- `pair.rejected`, rule `signature`: the proof did not match the key.
- `worker.connect` on every Welcome, `worker.disconnect` when the connection ends.
- `frame.invalid`: a frame that is not valid JSON. `frame.dropped`, rule `session-binding`: a
  handshake frame after Welcome, or a session not bound to this connection.
- `session.bind`: a session re-bound after a reconnect.

## Failure cases

- Wrong signature: the worker gets `Rejected` "The signature does not match the key." and the tab
  shows "The broker refused this worker: ...". It retries with backoff.
- The person clicks "No, cancel" (`POST /api/pairings/{id}/reject`): the worker gets `Rejected`
  "Pairing was not confirmed." The same happens when the wait ends any other way.
- The broker is not running: the tab shows "Not connected: cannot reach the broker: ...
  Retrying...". Retries start at once, then back off with jitter up to 8 s (`backoff`).
- The worker closes its tab while pairing: the pairing leaves the website.

## Differs from the spec

- Spec F-1 step 2: the website shows an install command with a one-time code. Built: the
  website shows `mkdir -p <folder> && cd <folder> && muster worker`. The code comes from the
  challenge nonce and the key, not from a one-time token, and it does not expire.
- Spec step 4: a short-lived certificate, labels and a setup check. Built: none. Trust is the
  stored public key; a signed challenge on every connection is the proof (CLAUDE.md, Pairing).
- Spec steps 5 and 6 (sign in to Claude and Codex, a first check task): not built. GitHub sign-in
  (`/api/auth/github`, audit `auth.sign_in`) is separate from pairing.
- R-01 asks for a passkey to confirm the code. Not built (the passkey row is Recommended).
- Pending pairings have no limit (`docs/projects/alpha-local/status.md`, known limits).

## Tests

- `crates/broker/tests/pairing.rs`: `unknown_key_gets_a_code_and_no_trust_until_confirm`,
  `wrong_signature_is_rejected`, `a_signature_from_another_key_is_rejected`,
  `rejected_pairing_trusts_nothing`, `a_pairing_is_removed_when_its_worker_disconnects`,
  `a_ping_while_pairing_keeps_the_pairing`.
- `crates/broker/tests/session_binding.rs`: `after_reconnect_old_sessions_need_a_rebind`,
  `a_forged_field_naming_another_worker_is_ignored`, `a_frame_over_max_frame_closes_the_connection`.
- `crates/worker/tests/worker.rs`: `pairing_handshake_and_key_file_mode`,
  `reconnects_after_broker_restart_and_rebinds_sessions`.
- `cargo xtask e2e`, step 3: four workers pair; the code on the website is checked against each
  worker's terminal before "Yes, same code" is clicked (`web/e2e/owner.e2e.ts`).
