# Performance when machines are far apart

Status: research note and proposals. Nothing here is Decided. Numbers marked [E] are estimates to
be replaced by measurements from SP-7.

## The situation

Each worker is a different machine, and the machines can be in different places: one at home in
site A, one at the office in site B, the broker somewhere else. In the current spec every byte
between the browser, the communicator and the workers goes through the broker ("relay now, direct
connection later"), and agent-to-agent calls are relayed through it for policy and audit.

That is fine for small control messages. It is not fine for bulk data or for anything interactive
when the broker is far from both machines.

### What a hop costs [E]

| Path | Round trip [E] |
|---|---|
| Same LAN | about 1 ms |
| Same city or country, different ISPs (for example Hanoi to Ho Chi Minh City) | 20 to 40 ms |
| Vietnam to Singapore | 30 to 50 ms |
| Vietnam to US East | 220 to 260 ms |

A call from worker A to worker B through a broker in US East, with both machines in Vietnam, pays
about two long round trips: roughly 450 to 500 ms per request and reply [E], against 20 to 40 ms
direct. Bulk data is worse: it crosses the ocean twice, the broker pays the egress, and the
broker's uplink becomes the throughput ceiling for every machine at once.

## What travels between machines

| Traffic | Size | What matters | Today in the spec |
|---|---|---|---|
| Control: dispatch, @messages, approvals, lease renewals, health | small | correctness, a few hundred ms is fine (an agent turn takes seconds) | through the broker |
| Session event stream to the browser | medium, bursty | smooth streaming | through the broker |
| Remote terminal | tiny, constant | keystroke echo under about 100 ms | through the broker |
| Agent-to-agent calls (read a file, ask a question) | small to medium | latency adds up over many calls | through the broker |
| Large files (artifacts) | large | throughput, never sending the same bytes twice | object store, path not specified |
| Git (clone, fetch, push) | large on clone, small on push | throughput | through git-proxy on the broker |

## Proposals

### P1. Split the control plane from the data plane
The broker keeps every decision: who may talk to whom, the lease, the policy check, the audit line.
It does not have to carry the bytes. For bulk and chatty traffic the broker answers the policy check
with a short-lived signed ticket (sender, receiver, scope, expiry), and the two workers move the data
directly. Both ends report the transfer's metadata (size, hash, duration) to the audit log.
This keeps "every call is checked and audited" and matches "the broker does not keep the content of
conversations", but it changes how the Recommended row "Agent-to-agent calls go through the broker"
is read: the *decision* goes through the broker, the *payload* does not. Needs the owner's decision.

### P2. Direct worker-to-worker path, with the relay as fallback
QUIC between workers with NAT traversal and hole punching; if that fails, fall back to the relay.
The research names iroh as the candidate for this path only, not for the broker tunnel
(`rust-transport.md`, S5). Identity stays ours: the direct connection uses the worker's enrolled key.
Machines on the same LAN find each other locally and never leave the building.

### P3. Relays close to the machines
The relay is a stateless forwarder. It can run in more than one region while the vault, policy and
audit stay in one place. A machine connects to the nearest relay (measured at enrollment and
re-checked over time). Even when P2 fails, two machines in Vietnam meet in Singapore, not in the US.

### P4. Large files never pass through the broker
Content-addressed chunks (fastcdc + blake3, already in the crate plan) mean only missing chunks
move. Workers upload and download with presigned URLs straight to the object store, in the region
closest to them. When another worker nearby already has the chunks, fetch from it over P2 first.

### P5. Keep Git traffic short
Each worker keeps a local mirror of the repository and creates worktrees from it, so a new task
fetches only new objects. Use partial clone (`--filter=blob:none`) for the first copy. git-proxy only
has to carry the small pushes and fetches, and it can run next to a relay (P3) rather than only in
the broker's home region. This must not weaken ADR-008: the ref policy stays in git-proxy.

### P6. Priorities and framing on every connection
One QUIC connection per peer with separate streams per kind, in this priority order: terminal,
control, session events, bulk. Bulk never starves the terminal (mesh-session already plans
priorities; S8 measures it). Control messages use a compact binary format (postcard or protobuf,
as `rust-transport.md` recommends) rather than JSON on the wire. Session event streams are batched
every 50 to 100 ms [E] and compressed with zstd. Use QUIC connection migration and 0-RTT resume so a
network change does not cost a full reconnect.

### P7. Route by distance as well as labels
The router already picks a machine by its labels. Add measured cost: round trip to the other
machines in the task's plan, to the object store and to GitHub. Tasks that talk a lot, or that read
each other's output, go to the same machine or the same site. The communicator states this reason
together with the labels (R-14).

## Measuring it

- SP-7 measures real numbers between at least two sites and the broker, through relay and direct.
- `simtest` gets latency, loss and bandwidth limits per link (turmoil supports this), so cross-site
  behaviour is tested on every commit, not only in the spike.
- Every message carries a send timestamp and the worker reports per-link round trip and throughput
  to telemetry, so the Machines screen can show "connected directly" or "via the website" with the
  real cost.

## Open questions for the owner

1. Accept P1: the broker decides and audits, the payload may go directly between workers?
2. Accept P3: relays in more than one region from the start, or one region first?
3. Where will the broker and the first relay run? This decides most of the numbers above.
