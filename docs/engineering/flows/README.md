# Flows, as built

Each file here follows one flow through the code as it is now: which frame, route or function
runs at each step, which file it lives in, what goes into the audit log, and what the person sees
when it fails. The files are numbered after the designed flows F-1 to F-9 in
`docs/product/spec/SPEC.md`, so the two can be read side by side. F10 has no spec flow.

**How these differ from the spec's flows.** The spec says what Muster must do. These files say
what the code does today, and each one ends with a "Differs from the spec" list.

**Rule.** These files describe the code as it is. If the code and a file here disagree, one of
them is a bug: fix the file in the same commit that changes the code (`docs/README.md`).

## The flows

| Id | Name | Starts when | Components | Built |
|---|---|---|---|---|
| [F01](F01-pairing.md) | Pairing | `muster worker` runs in a folder and connects | worker (`conn.rs`, `identity.rs`), broker registry, website | Yes. No certificate, labels or setup check |
| [F02](F02-task-dispatch.md) | Task dispatch | The person asks the communicator for work | website, broker API and relay, communicator (`claude -p`), worker session, agent, Git proxy, forge | Yes. No check step, no labels |
| [F03](F03-approval.md) | Approval | The agent asks for a tool its rules do not allow | agent, `muster hook`, worker session, broker relay, website | Yes. Website and tab only, no phone, no passkey |
| [F04](F04-messages.md) | Messages with @ and peer tools | The person sends `@name text`, or an agent calls `send` | website, broker relay, worker, `muster mcp --session`, communicator | Yes |
| [F05](F05-lease.md) | Lease | A session starts | broker vault and lease proxy, worker, agent | Stage 1 (own login) in use. Stage 2 built, tested against a fake upstream only. No renewal |
| [F06](F06-pause.md) | Pause and resume | The person presses Pause on a task | website, broker API, worker, agent process group | Pause by the person only. Sleep handling not built |
| [F07](F07-remote-terminal.md) | Remote terminal | (designed: the person turns on remote access) | none | No |
| [F08](F08-own-session.md) | Own session | The person types to an agent in a worker's tab | worker tab, agent, worker session, broker relay, Git proxy, forge | Yes |
| [F09](F09-watch-and-control.md) | Watch and take control | The person opens a session's Screen, or runs `muster attach` | website, broker relay, worker, `muster attach` | Yes. No resize from the website |
| [F10](F10-stop-and-offline.md) | Stop and offline | The person presses Stop, or closes a worker's tab | website, broker API and registry, worker, agent | Yes |

## Where the code is

| Part | Files |
|---|---|
| Wire frames | `crates/proto/src/worker.rs` (`WorkerMsg`, `BrokerMsg`, `StartSession`) |
| Browser API types | `crates/proto/src/api.rs` |
| Routes | `crates/broker/src/api.rs` (`router`) |
| Pairing and connections | `crates/broker/src/registry.rs` |
| Worker frames, delivery, screens | `crates/broker/src/relay.rs` |
| Communicator | `crates/broker/src/communicator.rs`, `crates/broker/src/mcp.rs` |
| Git proxy binding and audit | `crates/broker/src/git.rs`, `crates/git-proxy/src/` |
| Leases and vault | `crates/broker/src/lease.rs`, `crates/broker/src/vault.rs`, `crates/worker/src/lease.rs` |
| Worker main loop and tab keys | `crates/worker/src/lib.rs`, `crates/worker/src/tab.rs` |
| One session (pty, hooks, push) | `crates/worker/src/session.rs`, `crates/worker/src/git.rs`, `crates/worker/src/hook.rs` |
| Peer tools, attach | `crates/worker/src/mcp.rs`, `crates/worker/src/attach.rs` |
| Commands | `crates/muster/src/main.rs` (`broker`, `worker`, `attach`, `mcp`, `hook`, `doctor`) |

## Audit lines

Every audit line has an actor, an action, a target, a route (`kept` or `passes through`) and,
when a rule decided, the rule id. `Broker::record` and `Broker::record_detail` in
`crates/broker/src/lib.rs` write them. The action names in each flow file are copied from the
code. Two lines show up in several flows:
- `frame.dropped`, rule `session-binding`: a worker frame named a session that is not bound to
  its connection (`drop_frame` in `crates/broker/src/relay.rs`).
- `api.denied`: a caller the policy does not allow (`Broker::allow` in `crates/broker/src/api.rs`).
