# SP-6: Performance between machines in different places

**Status:** not started  
**Unblocks:** mesh-session (tool 2), the direct worker path, relay placement, router cost (R-14)  
**Sources:** `docs/research/perf-cross-site.md`, `docs/research/rust-transport.md` (S2, S5, S8)

## Question

When two workers are in different places and the broker is in a third, what does each path cost,
and which traffic must not go through the broker? Can two workers reach each other directly through
NAT, and how often does that fail?

## Experiment

1. Set up at least two sites (for example home and office on different ISPs) plus a broker in two
   candidate regions (one near the machines, one far away).
2. For each pair, measure round trip, throughput and jitter for: worker to broker, worker to worker
   through the broker, worker to worker through a nearby relay, and worker to worker direct
   (QUIC with hole punching; iroh as the first candidate).
3. Record how often the direct path connects behind home routers, office NAT, mobile hotspots and a
   network that blocks UDP.
4. Measure the workloads: 1,000 small control messages, a 30-minute session event stream, terminal
   echo while a 2 GB file transfers, a 2 GB artifact (relay versus presigned URL to the object store
   versus direct), and git clone and fetch of a large repository (through git-proxy versus a local
   mirror plus small fetches).
5. Repeat the worst links in `simtest` with the measured latency and loss, so the numbers become tests.

## What decides it

- **Direct path is worth building now** if it connects for most of the tested networks and cuts
  worker-to-worker round trip or transfer time by more than half against the relay.
- **Regional relays are needed** if, with the broker in the far region, terminal echo goes above
  about 100 ms or control round trips above about 500 ms for machines in the same country.
- **Large files and Git must bypass the broker** if transfers through it are slower than the
  presigned or mirror path, or if the broker's uplink limits more than one transfer at a time.
- **Fail**: if the direct path rarely connects, P2 is dropped for v1 and P3 (nearby relays) carries
  the load. Record the networks where it failed.
- Results replace the [E] estimates in `docs/research/perf-cross-site.md`.

## Result

Not run yet.
