# Rust transport stack research: broker + per-machine worker daemon

Date of research: 2026-11-26. Tags: [F] fetched this session (crates.io API / GitHub API / page), [S] web-search snippet only, [B] background knowledge, unverified.
Dates are crates.io `created_at` of the latest release unless noted. Stars/issues from the GitHub API on 2026-11-26.

## 0. Headline findings

1. The QUIC layer is solved. quinn 0.11.12 (2026-09-14) is the safe primary [F]. No Rust crate gives "QUIC primary + TCP/443 fallback + one mux abstraction" out of the box: that dual-transport session layer is the main thing to build.
2. HTTP/3 in Rust is the weak spot. `h3` is 0.0.8 (2025-05-06) and `h3-quinn` 0.0.10 (2025-05-06) on crates.io [F]; both are pre-0.1 although the repo is active (pushed 2026-10-08, 904 stars, 71 issues) [F]. Our tunnel does not need real HTTP/3: use raw QUIC streams with a custom ALPN, and use HTTP/3 only if browsers must hit the broker over QUIC.
3. gRPC over QUIC is experimental: tonic-h3 0.0.6 (2026-07-20, 4,854 downloads for that version) [F]; only its quinn backend is called production-ready by its own docs [S]. Tonic itself (0.14.9, 2026-10-29) is HTTP/2 only [F][B]. Recommendation: tonic over the multiplexed stream via a custom `Connector`/`Incoming`, or skip gRPC and use length-delimited protobuf/postcard frames.
4. iroh 1.5.0 (2026-11-19) [F], 13.1k stars [F], is built on `noq`, n0's quinn fork with QUIC multipath, address discovery and NAT-traversal drafts [F]. It is attractive as a relay/NAT layer for worker-to-worker traffic, but its identity model (endpoint public keys) and relay auth (bearer capability tokens at the websocket upgrade, no per-endpoint revocation, same capabilities for all endpoints) [F] do not match our mTLS + short-lived cert + per-worker revocation requirement. Verdict: do not make it the broker tunnel; evaluate only as an optional worker-to-worker direct-path accelerator (spike S5).
5. Rust has no step-ca equivalent worth depending on. Closest: Akamu, GPL-3.0, several forks, maturity unverified [S]. Build a small CA service on rcgen 0.14.10 + x509-parser 0.18.1 + rustls verifiers.
6. TLS-inspecting proxies break mTLS by design (the proxy terminates TLS and cannot forward a client certificate). The only reliable design is a second auth channel inside the proxied TLS (token-in-TLS mode), section 5.
7. Passkeys: webauthn-rs 0.6.2 (2026-10-31) [F], Kanidm project, 726 stars, 30 open issues, pushed 2026-11-26 [F]. Use it as is.

## 1. Tables per need

### 1.1 QUIC implementations

| Crate | Version / last release | Maturity | Missing for us | Verdict |
|---|---|---|---|---|
| quinn | 0.11.12, 2026-09-14 [F]; 449M downloads, 168M recent [F]; 5,365 stars, 212 open issues, pushed 2026-11-25 [F]; Apache-2.0 [F] | Most used Rust QUIC; production at many projects [B]. Still 0.x. rustls-based. Connection migration (server side: handles peer address change; client rebind via `Endpoint::rebind`) [B] | Multipath not in mainline (lives in the noq fork) [F]/[S]. No TCP fallback. No built-in "network changed" hook; we must call `rebind` on wake/interface change. mTLS needs our own rustls ServerConfig/ClientConfig wiring. | USE (primary) |
| noq | 1.5.0, 2026-11-19 [F]; 454 stars [F]; Apache-2.0/MIT [F] | Quinn fork by n0 with multipath, QAD, NAT-traversal drafts [F]. 1.x label, but only one major user (iroh) [B] | Single-vendor dependence; API drift from quinn | WATCH; adopt only if we need multipath (spike S4) |
| s2n-quic | 1.92.0, 2026-11-10 [F]; 894k downloads [F]; 1,381 stars, 307 open issues [F] | AWS; heavy testing and fuzzing; own TLS provider abstraction (s2n-tls or rustls) [B]. Very frequent releases | Smaller ecosystem (no h3-quinn-style glue beyond its own h3 bits); rustls provider less common than quinn's | Not chosen; fallback if quinn blocks us |
| quiche | 0.30.1, 2026-11-10 [F]; 12,892 stars, 377 issues [F]; tokio-quiche 0.23.0, 2026-11-10 [F] | Cloudflare; runs at their edge [B]. C-flavoured API (BoringSSL by default) | BoringSSL build pain on Windows/macOS cross-compile [B]; sans-io API means we write the event loop (tokio-quiche helps) | Not chosen |

### 1.2 HTTP/3 and WebTransport

| Need | Best option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| HTTP/3 core | h3 + h3-quinn | h3 0.0.8, h3-quinn 0.0.10, both 2025-05-06 [F]; repo 904 stars, 71 issues, MIT, pushed 2026-10-08 [F] | Pre-0.1; used by hyperium ecosystem and reqwest's experimental http3 [B] | No stable API; crates.io releases lag repo by 17 months | USE WITH A THIN WRAPPER, only if browsers must speak H3 to the broker. Otherwise skip. |
| WebTransport (server) | wtransport | 0.7.2, 2026-08-11 [F]; 723 stars, 48 issues [F] | Single maintainer [B]; own QUIC/H3 stack over quinn [B] | Its own mTLS plumbing is thin; would still need WS fallback | Not needed for worker tunnel. Optional for browser terminal. |
| WebTransport (kixelated) | web-transport-quinn 0.14.0 (2026-11-23) [F]; web-transport 0.14.1 (2026-11-23) [F]; repo 276 stars, 9 issues [F] | Very active, MoQ project [S]; includes `web-transport-ws` polyfill racing WS against QUIC [S] | Small user base; breaking releases each week | WATCH. Its "race QUIC vs WS" design is the closest prior art for our dual transport. |
| qmux / web-transport-ws | web-transport-ws 0.2.0 [S]; qmux 0.0.5 [S] | Experimental; "simplified QMux" framing over WebSocket [S] | Not production-proven | Prior art only |

### 1.3 TCP 443 fallback stack

| Need | Best option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| WebSocket client/server | tokio-tungstenite | 0.30.0, 2026-07-11 [F]; 382M downloads [F] | Very mature, de facto standard | Needs a mux on top; backpressure per sub-stream is ours | USE |
| HTTP/1+2 | hyper | 1.13.0, 2026-11-23 [F]; 1.18B downloads [F] | Industry standard | None | USE |
| HTTP/2 raw | h2 | 0.4.21, 2026-11-24 [F] | Mature | CONNECT-stream tunnelling pattern is ours to write | USE (alt fallback: HTTP/2 CONNECT streams give a native mux) |
| Web framework | axum | 0.8.9, 2026-04-14 [F]; 624M downloads [F] | Mature | WebSocket-upgrade handling for tunnels needs care with TLS-acceptor integration (serve with hyper-util + tokio-rustls for custom mTLS) | USE |
| TLS acceptor | tokio-rustls | 0.26.6, 2026-09-28 [F] | Mature | None | USE |
| Framing | tokio-util codecs | 0.7.20, 2026-10-09 [F] | Mature | None | USE |
| Service layering | tower | 0.5.3, 2026-01-12 [F] | Mature, slow release cadence | None | USE |
| Observability | tracing | 0.1.44, 2025-12-18 [F] | Mature | None | USE |

### 1.4 Multiplexing over a single TCP/WS byte stream

| Option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|
| yamux (libp2p/rust-yamux) | 0.14.1, 2026-09-21 [F]; 33M downloads [F] | Mature, production in libp2p [B]; stream-level flow control with window; known head-of-line behaviour and per-stream window tuning issues [B] | No priorities; no datagrams; no built-in keepalive semantics tuned for sleep/wake; no per-stream QoS (terminal must not starve behind a file transfer) | USE WITH A THIN WRAPPER for the TCP fallback |
| tokio-yamux | 0.3.20, 2026-08-17 [F] | Used by CKB [B] | Smaller user base | Alternative |
| h2 CONNECT streams | see above | Mature | Priorities deprecated in HTTP/2 [B] | Alternative |
| QMux / WebTransport-over-WS | [S] | Experimental | Not production | Watch |

Gap: the same `Session` trait (`open_bi`, `accept_bi`, `open_uni`, `datagram`, priorities, reset codes) must be implemented over both quinn and yamux-over-TLS/WS so the application code does not know which transport carries it. See tool T1.

### 1.5 gRPC / RPC

| Option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|
| tonic | 0.14.9, 2026-10-29 [F]; 493M downloads [F] | Mature on HTTP/2 | Native HTTP/3 not shipped; upstream issue #339 open [S] | USE (over our own stream connector) |
| tonic-h3 | 0.0.6, 2026-07-20 [F]; 22.7k downloads for 0.0.5 [F] | Experimental; quinn backend is the only one called production-ready [S] | Maintainer concentration; low adoption | Do NOT depend on it |
| grpc-quic | 0.2.0 [S] | Unverified | Unknown | Do NOT depend on it |
| Custom protobuf/postcard frames on QUIC streams | n/a | Simple | Must define schema evolution, error codes | Recommended for control messages. Keep tonic only if third-party gRPC clients are required. |

### 1.6 TLS, certificates, enrollment

| Need | Best option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| TLS | rustls | stable 0.23.46, 2026-10-14; 0.24.0-dev.3 on 2026-11-12 [F] | Mature, audited [B] | 0.24 will break API; pin 0.23 | USE (pin 0.23.x) |
| OS trust store verification | rustls-platform-verifier | 0.7.1, 2026-09-24 [F] | Used by Chromium-style projects and reqwest [B]. Uses Windows/macOS/Android system verifiers; Linux uses rustls-native-certs + openssl-probe [S] | Loads trust store once at start on some OSes, so a corporate root added later needs restart [S]; Linux webpki fallback has no CRL support [S]; interplay with our private broker CA needs a combined verifier | USE WITH A THIN WRAPPER |
| Native roots | rustls-native-certs | 0.8.5, 2026-10-13 [F] | Mature | Same as above | USE as helper |
| Cert generation | rcgen | 0.14.10, 2026-08-28 [F] | Mature, widely used [B] | Not a CA server; no OCSP/CRL signing helpers beyond basic CRL support [B] | USE |
| Cert parsing | x509-parser | 0.18.1, 2026-02-05 [F] | Mature (Rusticata) | Parse only; chain validation is rustls/webpki | USE |
| ACME client | instant-acme | 0.8.5, 2026-02-24 [F] | Good; Let's Encrypt for the broker's public cert | Not needed for client certs | USE (broker public cert only) |
| Private CA server | no equivalent to step-ca | Akamu (GPL-3.0, Codeberg, forks differ) [S]; bjorn-acme toolkit (marked not production) [S] | Not production | Whole CA workflow | BUILD OWN (T2) |

### 1.7 Human login

| Need | Best option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| WebAuthn relying party | webauthn-rs | 0.6.2, 2026-10-31 [F]; 10.1M downloads [F]; 726 stars, 30 issues [F] | Kanidm uses it in production [B]; security-audited by SUSE/Kanidm team [B] | No session/store layer, no account recovery flow, no axum glue | USE (we write the storage and recovery) |
| Authenticator side | passkey / passkey-types | 0.6.0, 2026-10-01 [F]; passkey-rs 307 stars, 24 issues [F] | 1Password; for building authenticators and test clients | Not needed in production, useful for integration tests | USE in tests only |

### 1.8 Reconnect, backoff, heartbeats

| Need | Best option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| Backoff | backon | 1.6.0, 2025-10-18 [F] | Maintained successor mindset; `backoff` is 0.4.0 from 2021-12-14 and unmaintained [F] | Jitter policy and cap fine; no sleep/wake awareness | USE backon (not backoff) |
| Sleep/wake detection | none | n/a | n/a | Need OS hooks: macOS IOKit power notifications, Windows `WM_POWERBROADCAST`/`PowerRegisterSuspendResumeNotification`, Linux logind `PrepareForSleep` over D-Bus [B]; plus network-change events (SCNetworkReachability, NotifyIpInterfaceChange, netlink) [B]. Monotonic-clock gaps are a portable fallback [B] | BUILD OWN (T4, small) |
| Heartbeats, leases | none specific | n/a | n/a | Lease table and fencing in the broker; application-level ping on a dedicated stream in addition to QUIC keepalive | BUILD OWN (T5, small/medium) |

### 1.9 Relay layer and prior art

| Item | Evidence | Lesson |
|---|---|---|
| iroh (n0) | 1.5.0, 2026-11-19; 13,112 stars, 228 issues, Apache-2.0 [F]. Relay is HTTPS upgraded to WebSocket on TCP 443; endpoints identified by public key; relay cannot read traffic [F][S]. Relay auth: bearer capability token at upgrade, signed by project API key, per-endpoint expiry, revocation only at API-key level, per-endpoint scopes planned not shipped [F]. Self-hosted `iroh-relay` has allowlist/denylist and HTTP-callout access modes (config keys vary by source) [S]. Docs warn that if a proxy blocks websocket upgrades iroh will not connect [S] | Good NAT traversal and relay code, but identity = key, not CA-issued cert. Could carry worker-to-worker bulk traffic with our broker as the authorizer of dials. Cannot replace the broker tunnel. |
| rathole | 14,508 stars, 98 issues, pushed 2026-08-23 [F]; crates.io 0.5.0 from 2023-10-01 [F] | Reverse tunnel with Noise/TLS and token per service; simple design. Not a library. Release lag suggests low maintenance of published crate. |
| pingora | 0.9.1, 2026-11-03 [F]; 28,060 stars, 334 issues [F] | Cloudflare proxy framework; proof that Rust handles edge load. Not a tunnel lib; heavy. Use only if we need an L7 proxy in front of the broker. |
| sozu | Not fetched [B] | Hot-reconfigurable reverse proxy; prior art only. |
| bore / frp | Not fetched [B] | bore = tiny Rust TCP tunnel with shared secret; frp (Go) has multiplexing and a token. Prior art for token design only. |
| GitHub self-hosted runner | Registration token expires after 1 hour; JIT config endpoint returns a single-use encoded config; ephemeral runners [S]. Runner polls the service outbound [S]. RSA key pair at registration and OAuth token exchange are from [B], not verified this session | Match for our enrollment: one-time token, outbound-only, ephemeral option. Our twist: key generated on worker, CA issues short-lived cert. |
| Teleport | Join tokens with TTL (e.g. 5 min), ephemeral tokens deleted after use, multiple join methods, agents open reverse tunnels outbound to proxy [S]; "bound keypair" join method exists [S] | Closest enrollment prior art. Short-lived certs + renewal over the tunnel + per-node revocation is exactly its model [B]. Copy: join methods as pluggable, bound keypair for re-join after cert expiry. |
| Tailscale / headscale | Not searched this session [B]. Pre-auth keys (reusable/ephemeral/tagged), node key generated on device, control server registers it; headscale is Go | Copy: node key never leaves device; ephemeral nodes; key expiry. |

## 2. Recommended crate stack

- Runtime: tokio. Logging: tracing + tracing-subscriber.
- Primary transport: quinn 0.11.x + rustls 0.23.x (aws-lc-rs or ring provider; verify Windows ARM and macOS build ergonomics, spike S6) + custom ALPN (for example `agentmesh/1`).
- Fallback transport: tokio-rustls + tokio-tungstenite 0.30 (WSS on 443, path-based) with yamux 0.14 on top; optional alternative: h2 CONNECT.
- Session abstraction: our `mesh-session` crate (T1) with two backends.
- Framing/control: tokio-util `LengthDelimitedCodec` + prost or postcard; tonic only if external gRPC clients matter.
- Broker HTTP: axum 0.8 + hyper 1.x + tower; hyper-util + tokio-rustls for the mTLS acceptor.
- Public cert: instant-acme. Private CA: our `mesh-ca` (rcgen 0.14 + x509-parser 0.18).
- Trust on workers: rustls-platform-verifier 0.7 combined with the pinned broker CA via a thin wrapper (T3).
- Human auth: webauthn-rs 0.6 + our session store.
- Reconnect: backon 1.6 + `mesh-wake` (T4).
- Optional: iroh for P2P path (spike S5), noq if multipath is needed (S4), web-transport-quinn for browser terminal (S7).

## 3. TLS-inspecting proxies and token-in-TLS mode

Problem [B]: an inspecting proxy terminates the worker's TLS, then opens its own TLS to the broker. Consequences: (a) UDP/QUIC is almost always blocked or dropped, so QUIC fails and we fall back to TCP 443; (b) the client certificate presented by the worker is never seen by the broker, so mTLS fails; (c) the proxy presents a certificate chained to a corporate root, so a worker that pins only the broker CA fails server verification; (d) some proxies reject WebSocket upgrades or strip `Upgrade`/`Connection` headers [S, from iroh docs on proxies]; (e) some buffer or time out long-lived streams.

Design (token-in-TLS mode), all [B] design proposals, to be validated in spike S1:

1. Detect the mode, do not configure it. On connect, the worker attempts mTLS first (QUIC, then TCP). If the broker does not see a client certificate but the TLS handshake succeeds with a non-broker issuer, the worker concludes an inspecting proxy is present.
2. Server verification: worker accepts the chain via the OS trust store (rustls-platform-verifier; the corporate root is installed there by IT), and additionally authenticates the broker inside the tunnel: the broker signs a challenge with its long-lived application key pinned at enrollment (so a proxy cannot impersonate the broker beyond observing traffic).
3. Client authentication inside TLS: after the WebSocket upgrade (or first stream), the worker sends a short-lived signed proof: the enrolled client certificate and a signature by the worker's private key over broker nonce + a TLS exporter value (RFC 5705/8446, `export_keying_material`). In direct mTLS mode the exporter value is identical on both ends, so the broker can verify it. Behind a proxy the exporter differs per leg and cannot be compared, so in proxied mode rely on the broker-issued single-use nonce plus signature only, and treat exporter binding as unavailable.
4. Bearer token alternative for the first enrollment only: the one-time token travels in the `Authorization` header or first frame. After that, the long-lived credential is the worker's key pair, never a bearer secret.
5. Revocation applies to both modes: broker keeps a per-worker certificate serial and key fingerprint list; proof-of-possession is checked on each reconnect and on a short renewal interval.
6. The inner protocol must be identical in both modes; only the outer authentication differs. Tell the user in telemetry which mode is active.
7. Fallback ordering: QUIC mTLS, then TCP 443 mTLS (WebSocket), then TCP 443 token-in-TLS, then HTTP long-poll as last resort if WebSocket upgrades are stripped [B]. HTTP long-poll is not provided by any crate; define as optional T7.
8. Security caveat: in proxied mode the proxy operator can read all tunnel traffic. If that is unacceptable, add an inner end-to-end layer (Noise or a second TLS inside the stream, keyed by worker/broker keys). This costs one extra handshake and a small crate (T6, optional).

## 4. Tools to build, ranked by risk (highest first)

| Rank | Tool | Description | Size |
|---|---|---|---|
| T1 | `mesh-session`: dual-transport session layer (high risk) | One async trait for a multiplexed session with ordered bidirectional streams, uni streams, datagrams, stream priorities, reset codes, flow-control hooks. Backend A: quinn. Backend B: yamux over tokio-rustls/WebSocket (binary frames, no text). Handles transport racing (happy-eyeballs: start QUIC, after 250 to 500 ms also start TCP, keep the winner, cache the winning transport per network for a while), reconnect with resumption semantics, per-stream priority emulation on yamux (separate weighted send queues so terminal beats file transfer), and uniform metrics. No existing crate does this; closest is web-transport + web-transport-ws, which is weekly-breaking and WebTransport-shaped [S]. | Large |
| T2 | `mesh-ca`: private CA and enrollment service | One-time token store (hashed, single use, TTL, bound to org/user), CSR submission where the key pair is generated on the worker, short-lived leaf certificates (hours to days) from rcgen, key usages and SAN carrying the worker ID, intermediate CA with offline root, renewal over the live tunnel, per-worker revocation (deny list checked at handshake via a custom `ClientCertVerifier`, plus CRL publishing for external tools), audit log, optional HSM/KMS signing. Must not be built on Akamu because of GPL-3.0 and unverified maturity [S]. | Medium |
| T3 | `mesh-trust`: verifier wrapper | Combines pinned broker CA, OS trust store (rustls-platform-verifier), corporate-root detection, and token-in-TLS broker-key challenge. Also reloads trust on OS change since the platform verifier may load once [S]. | Small to medium |
| T4 | `mesh-wake`: power and network event source | Cross-platform stream of Suspend, Resume, NetworkChanged using IOKit/SystemConfiguration (macOS), PowerRegisterSuspendResumeNotification and NotifyIpInterfaceChange (Windows), logind PrepareForSleep and netlink (Linux) [B]; drives quinn `Endpoint::rebind`, immediate reconnect and jitter-free first retry after wake. | Small |
| T5 | Heartbeat/lease protocol | Application heartbeat stream, lease with fencing token and server-side expiry independent of the transport, so that a half-open connection after sleep is detected within seconds; reconnect presents the previous session ID to resume leases. | Small to medium |
| T6 | Optional inner E2E layer | Noise or nested TLS inside the stream, for proxied mode where the proxy operator is untrusted. | Small |
| T7 | Optional HTTP long-poll transport | Last-resort backend for T1 when upgrades are stripped. | Medium |
| T8 | Git-proxy and file-transfer stream protocols | Not a transport gap. Git smart HTTP proxy and chunked, resumable, hash-verified transfer on top of streams. Needs backpressure design so bulk traffic does not starve control. | Medium |

## 5. Open spikes

- S1: Behind a real TLS-inspecting proxy (mitmproxy, Squid with ssl-bump, and a commercial one such as Zscaler or Palo Alto if available), verify: WSS upgrade survives; idle timeout; large upload buffering; token-in-TLS proof works; Windows root store picked up by rustls-platform-verifier with no restart.
- S2: Happy-eyeballs QUIC vs WSS: measure time-to-connect on UDP-blocked networks, and how quinn behaves when UDP is silently dropped (handshake timeout tuning).
- S3: Laptop sleep/wake on macOS, Windows, Linux: do quinn connections survive after wake with `rebind`? Time to detect dead connection. QUIC idle timeout and keepalive values vs NAT mapping lifetime. Compare with 0-RTT resumption and our own session resume.
- S4: noq vs quinn: multipath benefit for Wi-Fi to cellular handover; cost of being on a fork. Check whether quinn mainline plans multipath (not confirmed in search; RFC 10069 on multipath may exist [S], status unverified).
- S5: iroh as optional worker-to-worker path: can a custom mTLS identity be layered (iroh endpoint ID derived from our worker key)? Run `iroh-relay` with HTTP-callout access control against our broker. Check per-endpoint revocation workaround.
- S6: Build matrix: quinn + rustls with aws-lc-rs vs ring on Windows (x64, ARM64), macOS (arm64/x64), Linux (musl). Check binary size and cross-compile.
- S7: Browser terminal path: WebSocket via broker vs WebTransport (web-transport-quinn / wtransport); Safari support is flaky for long sessions per MoQ docs [S].
- S8: yamux under load: terminal latency while a multi-GB file transfer runs; window sizes; our priority emulation.
- S9: Per-worker revocation latency: verify that a revoked worker is dropped from live connections, not only denied at next handshake (needs broker-driven close).
- S10: Certificate lifetime vs offline period: choose TTL so a laptop asleep for days can re-enroll with a bound key pair (Teleport "bound keypair" pattern [S]) without a new token.
- S11: Verify claims tagged [B]: sozu, bore, frp, Tailscale/headscale enrollment details, GitHub runner RSA/OAuth/long-poll internals, quinn rebind behaviour.

## 6. Verdict summary

| Need | Verdict |
|---|---|
| QUIC | USE quinn |
| HTTP/3 | USE WITH A THIN WRAPPER (only if needed), otherwise skip |
| WebTransport | USE WITH A THIN WRAPPER, optional (browser) |
| WS / HTTP / web framework | USE tokio-tungstenite, hyper, axum, h2 |
| Mux over TCP | USE WITH A THIN WRAPPER (yamux) |
| Dual-transport session | BUILD OWN (large) |
| gRPC over QUIC | BUILD OWN thin framing; do not depend on tonic-h3 |
| rustls + platform verifier | USE WITH A THIN WRAPPER |
| rcgen, x509-parser, instant-acme | USE |
| Private CA / enrollment | BUILD OWN (medium) |
| WebAuthn | USE webauthn-rs |
| Backoff | USE backon |
| Sleep/wake + network events | BUILD OWN (small) |
| Heartbeat/lease | BUILD OWN (small to medium) |
| iroh as relay layer | USE WITH A THIN WRAPPER, optional, worker-to-worker only; not the broker tunnel |
