# Muster performance verification (loopback measurements)

Everything below was MEASURED on one machine, on loopback (127.0.0.1). No real network, no packet loss, no propagation delay, no TLS on the TCP/WebSocket paths (QUIC includes its mandatory TLS 1.3 handshake and encryption). Read the "real-network model" section before using any latency number.

Source and raw outputs: `/private/tmp/claude-501/-Users-0x1-Documents-agentics/cd9addf4-1c1b-499f-a66f-29784de46533/scratchpad/bench/` (README.md has the rerun commands; raw results in `results/claim*.txt`).

## Machine and versions

- Apple M4 Pro, 14 cores, 48 GB RAM, macOS 26.6.2 (Darwin 25.6.0), rustc/cargo 1.96.0, `--release`.
- macOS TCP defaults: sendspace/recvspace 128 KiB, autotune max 4 MiB.
- Crates: tokio 1.54.1, tokio-tungstenite 0.30.0 (tungstenite 0.30.0), quinn 0.11.12 (quinn-proto 0.11.19), rustls 0.23.46 (ring), rcgen 0.14.10, hdrhistogram 7.6.0, serde 1.0.229, serde_json 1.0.154, postcard 1.2.0, bincode 1.3.3 (3.x is not usable as a normal crate here), sha2 0.11.2, blake3 1.8.7.
- Method: closed-loop or paced senders, hdrhistogram percentiles, warm-up discarded, each case run at least 3 times; spread is shown as `median [min..max]` across runs. Machine was otherwise mostly idle but it is a desktop with other processes running.

## Pass/fail lines and changes to them

Claims 1 and 4 use the criteria in the task text (claim 1: relay adds <1 ms p50 and <5 ms p99 over direct). For the others I fixed these lines in my plan before running, but did not save them to a file before the runs, so treat this as my statement, not a record:
- Claim 2: 1000 tunnels use well under 200 MB RSS and under 5% of one core idle, under 10% at 100 msg/s.
- Claim 3: at least 10 MB/s (10x "a few MB/s") and p99 frame latency under 50 ms.
- Claim 4: "degrades badly" = interactive p99 at least 100x the alone-case and above 100 ms; remedy works if it brings p99 back within ~10x of alone.
- Claim 5: report numbers; no threshold. Claim 6: report mechanics; no threshold.

Changes and discarded runs (disclosure):
- Claim 4: the first run used a shaper that lost rate to timer overshoot (bulk ran at 2.1 MB/s instead of 6.25 MB/s). Fixed with bounded catch-up pacing, all claim-4 numbers below are from the rerun.
- Claim 6: the first run used a deterministic jitter seed, so all trials were identical. Seed now comes from the clock; numbers below are from the rerun.
- Claim 5: the first message was 404 B of JSON; I shortened it to 327 B to be nearer "300 B".
- No pass line was changed after seeing a result.

## Claim 1: relay hop adds little

Setup: A -> broker -> B versus A -> B direct, one-way latency (timestamp at sender just before write, at receiver after read), closed loop (one message in flight), 20,000 msgs (gap 0) or 3,000 msgs (1 ms gap between messages), 3 runs each. Broker does a HashMap policy lookup (src -> deny set), appends one audit line (seq, wall time, src, dst, len, verdict, hash) with a hash chain (SHA-256 or blake3 over prev-hash + line), one `write(2)` per record, no fsync. Broker and both workers are tasks in one process (multi-thread tokio runtime).

Criterion: (relay p50 - direct p50) < 1 ms and (relay p99 - direct p99) < 5 ms.

| Transport, size, pacing | direct p50 / p99 (us) | relay + policy + SHA-256 audit p50 / p99 (us) | delta p50 / p99 (us) |
|---|---|---|---|
| TCP 200 B, back-to-back | 13.0 [12.8..13.0] / 29.5 [28.8..29.9] | 24.8 [24.5..24.9] / 61.6 [58.5..69.1] | +12 / +32 |
| TCP 4 KB, back-to-back | 13.4 / 28.9 | 26.5 / 49.9 | +13 / +21 |
| TCP 200 B, 1 ms gap | 42.8 / 191 | 83.1 / 305 | +40 / +114 |
| TCP 4 KB, 1 ms gap | 46.7 / 487 | 94.6 / 705 | +48 / +218 |
| QUIC 200 B, back-to-back | 26.4 / 47.5 | 47.0 / 87.2 | +21 / +40 |
| QUIC 4 KB, back-to-back | 37.3 / 63.4 | 69.6 / 122 | +32 / +59 |
| QUIC 200 B, 1 ms gap | 77.6 / 589 | 133 [128..136] / 1031 [715..1183] | +56 / +442 |
| QUIC 4 KB, 1 ms gap | 97.7 / 941 | 184 [176..185] / 1480 [1027..1782] | +86 / +539 |

Other measured facts (see `results/claim1.txt` for all spreads):
- Policy-only relay (no audit) is within 2-3 us p50 of the audit versions; blake3 and SHA-256 give the same latency. The hash itself costs 110 ns (SHA-256, 200 B) / 278 ns (blake3, 200 B) / 2.2 us vs 2.5 us (4 KB) on this CPU (claim 5 run).
- The 1 ms-gap cases show p99 of 0.2-1.0 ms even for the DIRECT baseline and max outliers of 3-30 ms: that is macOS scheduler/timer wake-up jitter, not relay cost. The relay delta is small compared with it.
- Durable audit: with `fsync` (`File::sync_data`) after every audit record, TCP 200 B relay p50 = 4.0 ms [4.00..4.01], p99 = 5.9 ms (1,000 msgs x 3). That breaks the p50 line by itself (+4 ms). On macOS Rust's sync calls most likely map to F_FULLFSYNC, which is slower than Linux fdatasync on NVMe; I did not measure Linux.

Verdict: **VERIFIED** for relay processing cost with a buffered (non-fsync) audit append: about +12 to +90 us p50 and at most +0.54 ms p99 on loopback, 1-2 orders of magnitude inside the line. **Not met** if the audit must be fsynced per message (+4 ms on this machine). WebSocket framing in the relay path and TLS were not measured.

## Claim 2: 1000 idle tunnels, 15 s heartbeat

Setup: broker is its own OS process; all workers are tasks in a second OS process (n connections from one process, all to 127.0.0.1). Each worker pings every 15 s (random phase, so 66.7 pings/s total at n=1000) and the broker answers. Broker BufReader 8 KiB per connection, policy for 2000 ids, audit on (SHA-256 chain, write per message). RSS and CPU time sampled with `ps`. Idle window 30 s; load window 20 s at 100 msgs/s total (200 B, round-robin over workers, each routed to another worker). Three runs each at n=1000.

| Transport | n | RSS empty -> connected | per connection | idle CPU (% of one core) | CPU at 100 msg/s | e2e latency p50 / p99 at 100 msg/s |
|---|---|---|---|---|---|---|
| TCP (plain) | 1000 | 7.3 -> 18.3 MB (18.3-18.4 across runs) | 11.3-11.4 KB | 0.17-0.23% | 0.68-1.02% | 102-150 / 385-758 us |
| QUIC (quinn) | 1000 | 8.3 -> 62.4-62.5 MB | 55.4-55.5 KB | 0.57-0.60% | 1.51-1.61% | 136-143 / 336-416 us |
| TCP | 100 | 7.3 -> 8.6 MB | 13 KB | 0.03% | 0.44% | 95 / 220 us |
| QUIC | 10 | 8.3 -> 10.5 MB | (fixed overhead dominates, not meaningful) | 0.00% | 1.22% | 125 / 346 us |

Caveats: RSS excludes kernel socket buffers and kernel TCP state, so the TCP per-connection figure is understated relative to "total memory used by the box". No TLS on the TCP path (a real 443 deployment adds rustls state, probably tens of KB per connection; not measured). CPU is a fraction of one M4 Pro performance core; a small cloud vCPU is slower by a factor I did not measure (a 3-5x slowdown would still be under 3% idle). All 1000 clients are in one process, so there is no per-client fd/CPU separation, and all delivered 2001/2001 messages.

Verdict: **PARTIAL**. Memory and CPU are very small (62 MB and 0.6% idle for 1000 QUIC tunnels; 18 MB and 0.2% for TCP), so there is a large margin, but "small box" and TLS-terminated TCP were not tested.

## Claim 3: terminal stream throughput through the broker

Setup: worker -> broker -> browser-side client, 1024 B frames, sender writes as fast as it can for 5 s (flat-out) or paces 2 frames per ms (about 2 MB/s). Latency per frame is sender write time to receiver read time. Broker does policy lookup; "audit" rows add one hash-chain audit record per frame. 3 runs each. Payload MB/s counted (1024 B per frame).

| Transport | Mode | MB/s | frame latency p50 / p99 (ms) |
|---|---|---|---|
| TCP | flat-out, no audit | 309 [284..327] | 5.7 [5.5..23.1] / 9.1 [8.8..30.6] |
| TCP | flat-out, audit per frame | 161 [147..162] | 10.5 / 14.8 |
| TCP | paced ~2 MB/s | 2.0 | 0.1 / 0.2 [0.2..0.3] |
| QUIC | flat-out, no audit | 159 [156..160] | 7.1 / 8.3 |
| QUIC | flat-out, audit per frame | 130 [128..131] | 9.2 / 10.9 |
| QUIC | paced ~2 MB/s | 2.0 | 0.1 / 0.6 [0.5..0.7] |

Flat-out latency is queueing in socket buffers (the sender is faster than the receiver loop), not per-frame processing; the paced rows show the latency a real terminal would see. Criterion (at least 10 MB/s, p99 under 50 ms): met by a factor of 13 to 30 in the slowest case, but only the TCP flat-out run with a 30 ms p99 outlier came near the latency line.

Verdict: **VERIFIED** for the broker's capacity (one process, one stream). Not verified: end-to-end throughput, which on a real path is bounded by the link and by TLS/WebSocket framing, neither of which was in this path.

## Claim 4: head-of-line blocking

Setup: one client, one server, one "tunnel" connection. A 64 B interactive ping is sent every 5 ms and the server echoes it; round trip includes any queue wait (timestamp taken when the ping is created, before it enters the send queue). While pings run, a 100 MiB bulk transfer is sent on the same connection in the same direction as the pings. The bottleneck is a userland shaper placed between client and server: 50 Mbit/s (6.25 MB/s), for TCP a byte pump (4 KB chunks, so queueing is in kernel socket buffers), for QUIC a UDP forwarder with a 128 KB drop-tail queue (about 20 ms at that rate). There is no propagation delay. Bulk throughput was 6.2 MB/s in every shaped case (so prioritisation cost no throughput). 3 runs per loaded case, 2 for "alone". Chunk size 16 KB unless noted; the FIFO queue holds 16 frames; the priority scheduler's bulk queue holds 2 frames.

| Case (50 Mbit/s link) | interactive RTT p50 / p99 (ms) |
|---|---|
| (a) TCP, interactive alone | 0.1 / 0.3 |
| (a) WebSocket, alone | 0.1 / 0.3 |
| (a) QUIC, alone | 0.2 / 0.4 |
| (b) TCP, naive FIFO framing, 16 KB bulk frames | 308 [303..321] / 355 [355..365] |
| (b) TCP, FIFO, 64 KB bulk frames | 356 [356..395] / 490 [463..513] |
| (b) WebSocket, FIFO, 16 KB | 310 / 356 |
| (c) TCP, app-level priority scheduler (interactive queue drained first), default socket buffers | 265 [262..274] / 310 [304..310] |
| (c) WebSocket, same scheduler | 264 [244..271] / 304 [272..310] |
| (c) TCP, scheduler plus 16 KB socket buffers on every socket in the chain | 76.0 / 95.6 |
| (c) QUIC, interactive and bulk on separate streams, equal priority | 18.0 [17.9..18.1] / 22.4 |
| (c) QUIC, separate streams, interactive priority 10 vs bulk 0 | 17.4 [17.4..17.7] / 21.8 [21.8..22.2] |

Unshaped loopback ("direct", no bottleneck): the 100 MiB moves in about 30 ms (2-8 GB/s for TCP, about 295 MB/s for QUIC), interactive RTT stays 0.0-0.3 ms for TCP/WS (QUIC: p50 about 1 ms, p99 6-10 ms but only 44-52 samples). So on a fast link there is no visible blocking.

What this shows, and what it does not:
- Sharing one TCP/WebSocket connection with a bulk stream under a 50 Mbit/s bottleneck raised interactive RTT from 0.1 ms to about 300 ms (about 1000x). Degradation is real.
- An application-level priority scheduler alone barely helped on TCP (about 15% better, 265 vs 308 ms) because most of the delay is data already sitting in kernel socket buffers; it only helped substantially when in-flight bytes were also bounded (76 ms with 16 KB buffers, and that figure still contains whatever the four chained sockets on macOS held).
- Separate QUIC streams removed the sender-side queue: RTT about 18 ms, which is essentially the 128 KB bottleneck queue I chose (20 ms at 50 Mbit/s). Setting a stream priority made no measurable difference over equal priority, because a sparse interactive stream already gets scheduled promptly; priority did not help with the standing queue in the network.
- The absolute numbers (300 ms, 76 ms, 18 ms) are properties of my rig. The TCP rig has four chained socket buffers with no loss signal; the QUIC rig has one bounded 128 KB queue. They are not an equal-queue comparison. Real paths have one sender buffer plus router buffers. Use them for direction and order of magnitude only.
- The design says bulk transfers do not use the tunnel at all; this test is the "what if something large does" case.

Verdict: **PARTIAL**. Degradation with FIFO sharing: VERIFIED. "Separate and prioritised streams fix it": QUIC separate streams fix the sender-side blocking (verified), TCP/WebSocket application priority does not fix it by itself (refuted for that variant), and QUIC priority levels were not shown to matter. WebSocket was only tested in this claim, with plain TCP underneath.

## Claim 5: JSON vs binary

Message: struct with ids, timestamps, from, to, thread uuid, optional reply_to, kind, priority enum, 3 tags, ~75 char body, token count. 1M iterations per measurement x 3 runs, `black_box` on input and output.

| Format | size | encode (allocating Vec) ns | decode ns | encode+decode ns | encode into reused buffer ns |
|---|---|---|---|---|---|
| serde_json | 327 B | 363 [360..364] | 559 [556..568] | 920 [919..931] | 253 [253..257] |
| postcard | 195 B (-40%) | 261 [253..262] | 293 [293..293] | 554 [546..555] | 74 [73..76] |
| bincode 1.3 | 271 B (-17%) | 71 [68..74] | 273 [270..277] | 342 [340..351] | 42 [42..48] |

For scale: a relay hop measured 12-90 us p50; JSON encode+decode is 0.9 us. At 100 msg/s JSON costs 0.01% of a core.

Verdict: **VERIFIED** as a comparison (binary is 1.7x to 2.7x faster and postcard is 40% smaller), but the difference is irrelevant at this design's scale.

## Claim 6: reconnect

Setup: in-process TCP broker on loopback; worker keeps one tunnel; on drop it re-dials with exponential backoff, full jitter: delay = random(0, min(30 s, 0.5 s x 2^attempt)); on connect it sends hello and replays one unacked message, and "resumed" is when the broker's ack arrives. Real networks add DNS, RTT x handshake round trips, and slow-path loss; none of that is here.

| Scenario | Result |
|---|---|
| A. socket killed, broker up, first retry jittered in [0, 500 ms] (3 sets x 30 trials) | resume p50 201 ms [130..250], p99 452 [436..497], min 12 [2..61], max about 450-500 ms |
| A2. same, but first retry immediate (then jitter) | resume p50 1.6 ms [1.5..1.6], max 1.9 [1.8..3.6] ms |
| B. broker down 3.0 s, then back (15 trials) | after broker returns: p50 1.98 s, p90 3.4 s, min 0.13 s, max 4.3 s |
| B2. time-scaled 1/10 (base 50 ms, cap 3 s), 8 s outage (4 trials) | after broker returns: 0.7, 0.9, 1.2, 2.5 s (all under the 3 s cap) |
| C. 1000 workers, broker down 2 s then restarted (3 runs) | after broker returns: p50 0.83-0.97 s, p99 6.9 s, last worker 8.8 / 13.8 / 15.2 s |

The cap of 30 s was not exercised at real scale (that would need a 60+ s outage per trial); B2 shows the mechanism at 1/10 scale only. The handshake plus replay itself costs about 1-2 ms on loopback; everything else is the backoff delay. In case C the broker accepted 1000 reconnects without trouble; the time is spread out by the jitter, not limited by the broker.

Verdict: **VERIFIED** for the mechanics (resume works, replay delivered, cap and jitter behave as designed). Real-network reconnect time is not measured.

## Real-network model

Take the broker in a datacenter at RTT R from each endpoint (R = 20 to 80 ms), loopback processing as measured (relay + policy + audit about 0.03-0.2 ms p50, under 0.6 ms extra p99 even with timer jitter).

| What the user feels | Formula | R = 20 ms | R = 80 ms |
|---|---|---|---|
| Chat / agent message, worker A -> broker -> worker B | R_A/2 + R_B/2 + about 0.1 ms | about 20 ms | about 80 ms |
| Same message if A and B sit on the same LAN and could go direct | about 1 ms direct; relay adds R | +20 ms | +80 ms |
| Keystroke echo in a remote terminal, browser -> broker -> worker -> broker -> browser (both legs R) | 2R + processing | about 40 ms | about 160 ms |
| Same keystroke over a direct SSH-style path (user to worker RTT r) | r | 5-30 ms | |
| Reconnect after a drop, QUIC (1 RTT handshake) + first-retry jitter | R + 0..500 ms (or + 0 with an immediate first retry) | about 20 ms to 0.5 s | about 80 ms to 0.6 s |
| Reconnect, TCP + TLS 1.3 + WebSocket upgrade (about 3 RTT) | 3R + jitter | about 60 ms | about 240 ms |
| Chat token stream at tens of tokens/s | adds R once, throughput unaffected (kilobytes/s) | | |
| Terminal behind a competing transfer on one TCP tunnel | adds the bottleneck queue; my rig saw about 300 ms | | |

Interpretation: a datacenter broker at 20 ms makes chat and terminal fine (40 ms echo is below the roughly 100 ms where typing feels laggy). At 80 ms the relayed keystroke echo of about 160 ms feels sluggish and a direct path would be 2-5x better. This is arithmetic on assumed RTTs, not a measurement. TLS handshake CPU, packet loss (a lost packet stalls a whole TCP/WebSocket tunnel for at least a retransmit timeout while QUIC stalls only the affected stream), congestion, NAT timeouts and mobile roaming are not modelled.

## Findings that change the design

1. Do not count on a priority scheduler on TCP/WebSocket. The head-of-line block lives in kernel buffers; priority only removed about 15%. What works: keep bulk off the tunnel (as designed), cap frame size around 16 KB, bound the send queue and in-flight bytes (small send buffer or equivalent), and use separate QUIC streams when QUIC is available. With QUIC, stream priority levels did not matter in this test; separate streams did.
2. JSON is fine for agent messages. Binary saves 0.5 us and 40% size at best; use it only if a size budget demands it. The hash chain is not the cost either (about 0.1 us).
3. The audit write path is the one performance trap: a per-message fsync costs about 4 ms on this Mac. Use buffered appends with group commit (flush on a short timer or batch), and decide explicitly whether a crash may lose the last few audit lines.
4. Connection limits are not a design constraint at 1 to 10 workers, and 1000 tunnels is cheap (TCP 11 KB, QUIC 55 KB per connection, at most 1.6% CPU of one core at 100 msg/s). QUIC costs about 5x memory and about 2.5x CPU of TCP per connection, still tiny.
5. Reconnect policy: with full jitter and a 30 s cap, a worker waits about 2 s on average and up to several seconds after a short broker outage, and a 1000-worker herd takes up to 15 s to fully return. For a personal tool use an immediate first retry (1.6 ms vs 200 ms median), jitter afterwards, and a lower cap (5-10 s); keep resume with replay.
6. Terminal path through the broker doubles the RTT a user feels compared with a direct path (2R vs r). If keystroke latency matters, the broker should be near the user, or terminals should connect direct and use the broker only for signalling.

## Still unverified

- Any real network: latency, loss, congestion, bufferbloat on actual routers, NAT/firewall timeouts, QUIC blocked on UDP (so how often the TCP 443 fallback is needed).
- TLS cost over TCP and WebSocket (handshake CPU, per-connection memory, throughput); WebSocket framing in the relay path and in the 1000-connection test.
- A small-box broker (1 vCPU, 512 MB-1 GB): CPU figures are from a 14-core M4 Pro; RSS excludes kernel socket memory.
- Linux behaviour (epoll, fdatasync cost, default socket buffers); everything here is macOS.
- Equal-queue comparison of TCP vs QUIC for head-of-line blocking; bulk in the receive direction; many concurrent streams; 0-RTT/session resumption; QUIC connection migration.
- Broker with many concurrent heavy streams (only one terminal stream was measured), and broker behaviour when a destination is slow (the relay holds a per-destination lock and awaits the write, so a stalled receiver can block senders; not measured).
- Reconnect with a real 30 s cap at full scale, DNS, and TLS handshake time.
