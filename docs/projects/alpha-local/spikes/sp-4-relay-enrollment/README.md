# SP-4: Relay and enrollment

**Status:** not started  
**Unblocks:** F-1, F-7, R-01, R-02, mesh-session (tool 2), mesh-ca (tool 6), term-relay  
**Sources:** `docs/research/rust-transport.md` (S1, S2, S8, S9, S10)

## Question

Can a machine connect outward to the broker with no inbound ports, fall back from QUIC to TCP 443 / WebSocket when UDP is blocked or a TLS-inspecting proxy is in the way, and enroll like a GitHub runner: one-time token, key pair made on the machine, short-lived mutual-TLS certificate, revocation?

## Experiment

1. Minimal broker and worker: quinn with a custom ALPN, and a fallback over WebSocket + yamux on 443.
2. Run behind: a network that drops UDP silently, mitmproxy, Squid with ssl-bump, and a commercial inspecting proxy if available. Measure time to connect and whether the fallback survives idle timeouts and large uploads.
3. Enrollment: one-time code shown on both sides (R-01), CSR from a key made on the machine, certificate signed with rcgen, short lifetime. Revoke a worker and measure how fast live connections drop, not only the next handshake.
4. Open a terminal stream while a large file transfers and measure terminal latency.

## What decides it

- **Pass**: connects on every network in the list within 5 seconds (QUIC or fallback), enrollment works end to end with the code check, a revoked worker is dropped from live connections within 10 seconds, and terminal keystrokes stay interactive during a large transfer.
- **Fail**: any network where neither path connects, or revocation that only applies at the next handshake. Record which and why.
- The result settles the Recommended rows on outbound connection and enrollment.

## Result

Not run yet.
