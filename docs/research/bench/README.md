# Muster loopback benchmarks

Single Rust crate, release build, everything on 127.0.0.1. Results of the last run are in `results/`.

    cargo build --release
    B=./target/release/muster-bench
    $B relay        # claim 1: relay hop latency, TCP and QUIC, 200 B / 4 KB   (~6 min)
    $B idle tcp 1000 30 20 100 1 17001   # claim 2: kind n idle_s load_s msgs/s audit(0|1) port
    $B idle quic 1000 30 20 100 1 17002
    $B term         # claim 3: terminal throughput through broker             (~1.5 min)
    $B hol          # claim 4: head-of-line blocking (optionally: $B hol quic) (~25 min)
    $B serde        # claim 5: json vs postcard vs bincode                    (~1 min)
    $B reconnect    # claim 6: reconnect mechanics                            (~3 min)

Notes
- Run one benchmark at a time; they are CPU/scheduler sensitive.
- `idle` spawns the broker and the clients as two separate OS processes (clients: all n tunnels in one process)
  and samples the broker with `ps` (RSS, CPU time). QUIC writes a self-signed cert to `results/cert.der`.
- Audit log goes to /tmp/muster-bench-audit.log (hash chain, one write(2) per record, no fsync unless stated).
- Claim 4 uses a userland shaper (TCP byte pump / UDP drop-tail queue of 128 KB) as the bottleneck link;
  there is no real network, no loss other than the shaper's tail drop, and no propagation delay.
- Source: src/net.rs (framing, TCP/QUIC pairs), broker.rs (policy + hash-chained audit + relay),
  relay.rs (claims 1,3), idle.rs (2), hol.rs (4), serde_b.rs (5), reconnect.rs (6).
