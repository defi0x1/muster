# SP-3: Pause and resume after sleep

**Status:** not started  
**Unblocks:** F-6, R-07, mesh-session (tool 2), simtest (tool 9), mesh-wake  
**Sources:** `docs/research/rust-transport.md` section 5 (S3), `docs/research/rust-platform.md`

## Question

When a laptop lid closes, what survives: the agent process, its session, and the connection to the broker? Should a sleeping machine pause its tasks, or should they be re-queued after a time limit?

## Experiment

1. On macOS, Windows and Linux: start a session that is streaming, close the lid (or force sleep) for 1 minute, 30 minutes and 8 hours, then wake.
2. Record: is the agent process alive, does its next API call succeed, did the lease expire, does the QUIC connection survive (`rebind`) or need a new handshake, and how long until the broker notices the machine is gone.
3. Repeat with the network changed during sleep (Wi-Fi to another network).
4. Build the same fault in `simtest` (sockets die silently on sleep) so the result becomes a repeatable test.

## What decides it

- **Pause wins** if on all three systems the agent process survives and the session can continue (directly or via the agent's resume) after a new lease, with no lost work, for sleeps up to 8 hours.
- **Re-queue wins** if the session cannot be continued reliably on any of the three systems; the spec then needs a time limit.
- Either way: detection time for a dead connection and the QUIC idle and keepalive values are recorded, and the decision updates the Open row in the spec.

## Result

Not run yet.
