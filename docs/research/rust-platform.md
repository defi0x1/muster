# Rust platform research: GitHub App, Git workers, CAS storage, broker, worker app, observability

Date: 2026-11-26. Tags: [F] fetched this session, [S] search snippet, [B] background knowledge, unverified.
Method note: versions and "last release" dates are [F] from the crates.io API (queried 2026-11-26, "updated_at" = last publish of any version). GitHub docs facts marked [F] were fetched from docs.github.com. Anything about design behaviour, maturity or gaps without a fetch is [B]. No GitHub star/commit data was obtained (unauthenticated GitHub API returned nothing), so "maturity" is judged from crates.io download counts [F] plus background [B]. Verify every [B] item with a spike before committing.

Verdict legend: USE / WRAP (= USE WITH A THIN WRAPPER) / BUILD.

---
## 1. GitHub integration (GitHub App)

Facts from docs [F]:
- Installation token expires after 1 hour; scope to repos with `repositories` or `repository_ids` (up to 500) and narrow `permissions` in `POST /app/installations/{id}/access_tokens`; omitting both gives all granted repos/permissions. JWT is sent as `Bearer`, not `token`.
- Primary limit for installation tokens: 5,000 req/h base (15,000 on GHEC orgs); +50/h per repo beyond 20 and +50/h per user beyond 20 users, cap 12,500/h.
- Secondary limits: 100 concurrent requests (REST+GraphQL shared); 900 points/min REST, 2,000 points/min GraphQL; GET=1 pt, most writes=5 pts; CPU time 90s per 60s (max 60s GraphQL); content creation about 80/min and 500/h; limits "may change without notice" and there is no way to query secondary-limit status.
- Merge queue: the branch-protection doc page documents no enqueue API; webhook is `merge_group` (`checks_requested`); CI must trigger on `merge_group` (Actions) or on pushes to `gh-readonly-queue/{base}` branches (third-party CI); no wildcard in the branch rule.
- JWT alg/exp details were not on the fetched page [F]; [B] RS256, exp max 10 minutes, iat backdated 60s for clock drift.
- [B] Enqueue is available via GraphQL `enqueuePullRequest` / `dequeuePullRequest` mutations (verify). [B] `gh` CLI and the REST API for auto-merge are alternatives; GraphQL `enablePullRequestAutoMerge` is the usual path.

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| REST client | octocrab | 0.54.9, 2026-10-31 [F] | High downloads (20M) [F]; typed models, GitHub App auth built in (JWT + installation tokens) [B]; pre-1.0 with frequent breaking minors [B] | Models lag API (new fields/endpoints, merge queue, checks edge cases) [B]; no secondary-rate-limit/retry middleware that honours `Retry-After` and points budget [B]; no per-repo-scoped token cache [B] | WRAP |
| JWT signing | jsonwebtoken | 12.0.0, 2026-11-13 [F] | Very high (258M) [F]; de-facto standard [B] | Nothing. Pick one crypto backend feature (aws_lc_rs vs rust_crypto) [B] | USE |
| Webhook HMAC | hmac + sha2 + `subtle` constant-time compare | hmac 0.13.0, 2026-03-29 [F] | RustCrypto, mature [B] | Header parsing `X-Hub-Signature-256`, replay/delivery-id dedupe [B] | USE (20 lines in our code) |
| GraphQL client | cynic (code-first) or graphql_client (schema-first) | cynic 3.14.0, 2026-07-12 [F]; graphql_client 0.16.0, 2026-01-15 [F] | Both maintained; graphql_client is larger by downloads (37M) [F] | GitHub GraphQL schema is huge; codegen compile time heavy [B]. Few queries needed (merge queue, bulk status). Simplest: hand-written `serde` structs over reqwest | USE cynic only if more than about 10 queries; else raw reqwest |
| Probot-like framework | None found [B] (no maintained Rust equivalent that I could verify) | n/a | n/a | Event router, signature verification, delivery dedupe, retry/redelivery via `GET /app/hook/deliveries`, per-installation token cache, per-installation rate budget [B] | BUILD (`gh-app` crate) |
| Rate limiting / retries | governor 0.10.4, 2025-12-16 [F]; backon 1.6.0, 2025-10-18 [F]; tower | mature [B] | Per-installation token bucket in points (REST 900/min, GraphQL 2000/min), concurrency cap 100, honour `Retry-After` and `x-ratelimit-*` headers, abuse back-off [B] | covered by BUILD below | in `gh-app` |
| GitLab | `gitlab` crate | 0.1905.0, 2026-10-23 [F] | 6M downloads [F]; REST only, maintained by a community author [B] | Webhook verification (shared secret header), project-access-token flow [B] | WRAP, later |
| Forgejo/Gitea | forgejo-api | 0.12.0, 2026-10-15 [F] | Small (89K downloads) [F]; generated from the OpenAPI spec [B] | Pre-1.0; limited real-world use [B] | WRAP, later (or generate own client from OpenAPI) |
| Provider abstraction | none | | | `ForgeProvider` trait: create_branch, open_pr, set_check, merge, verify_webhook, mint_token(repo) | BUILD (trait only, in `forge` crate) |

Design advice [B]: REST for writes and simple reads; GraphQL for batched reads (PR + checks + review state in one call, 1 point) and merge-queue mutations. Prefer webhooks over polling to stay far under limits. One token per (installation, repo, permission-set), cached until about 50 min. Serialise content-creating writes per installation (80/min cap) with a queue.

---
## 2. Local Git on workers

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| Git engine | Shell out to `git` CLI for mutating/complex ops; gix for read paths (status, rev-parse, diff, object reads) | gix 0.91.0, 2026-11-22 [F]; git2 0.21.0, 2026-10-06 [F] | gix: very active, 59M downloads [F], pure Rust, still 0.x; clone/fetch good, push is partial and worktree/sparse/checkout and merge are incomplete [B]. git2: stable libgit2 bindings, C dependency, no sparse-checkout, weak worktree support, no partial clone [B] | gix push/sparse/partial-clone/full merge parity [B] | WRAP: `git-ops` crate that runs `git` as subprocess with env `GIT_TERMINAL_PROMPT=0`, `GIT_CONFIG_GLOBAL=/dev/null`, `core.hooksPath` locked, and uses gix only for fast reads |
| Worktrees | `git worktree add` via CLI | git CLI [B] | mature | Lifecycle (GC of stale worktrees, locks, per-task naming, disk quotas) [B] | BUILD small (inside `git-ops`) |
| Sparse checkout / partial clone | `git sparse-checkout set --cone`, `--filter=blob:none` via CLI [B] | | mature in git 2.3x [B] | none; must pin minimum git version | USE |
| Push over HTTPS with short-lived token | Pass token via `GIT_ASKPASS` or credential helper; never in URL or config [B] | | | | USE |
| Local credential helper | Implement the git credential-helper protocol (stdin `key=value`). gix-credentials 0.43.0, 2026-11-22 [F] parses/serialises the protocol | 42M downloads [F] | | Helper that talks to worker daemon over Unix socket / named pipe and returns a per-repo short-lived credential [B] | BUILD small (about 300 lines): `git-credential-<name>` binary + `gix-credentials` for protocol |
| HTTPS Git proxy so workers never hold GitHub tokens | No ready crate. Options: hyper 1.13.0 [F] + reqwest 0.13.5 [F] reverse proxy; pingora 0.9.1 [F] (heavy); axum + tower | | | Smart-HTTP passthrough (`/info/refs`, `git-upload-pack`, `git-receive-pack`) with streaming, gzip request bodies, auth by worker identity (mTLS or signed token), policy (allowed repo, allowed ref patterns, deny force-push, size limit), token injection from `gh-app` cache, audit log [B] | BUILD (`git-proxy`, ~2-3 kLOC). Highest-value security component. Worker sets `url.<proxy>.insteadOf=https://github.com/` and talks only to broker |
| Ref policy on push | Parse pkt-line commands in receive-pack request to enforce ref allow-list before forwarding [B] | gix-packetline exists [B] | | | part of `git-proxy` |

Alternative [B]: skip the proxy and mint a repo-scoped, 1h installation token per task and hand it to the worker via askpass. Simpler, but the worker then holds a live token; user requirement says workers must not, so proxy is the target. Ship token-via-askpass as phase 0.

---
## 3. Large-file storage (content-addressed, S3-compatible)

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| Object store abstraction | object_store (Apache Arrow) | 0.14.2, 2026-09-15 [F] | 116M downloads [F]; S3/GCS/Azure/local, multipart via `put_multipart`, conditional puts [B] | Resumable multipart across process restarts (handle persistence) is not exposed [B]; no content-addressed layer | USE |
| Alternative | opendal | 0.59.5, 2026-10-18 [F] | Apache project, many backends [B]; still 0.x with fast churn [B] | heavier API surface | optional; choose object_store unless we need exotic backends |
| Direct S3 SDK | aws-sdk-s3 | 1.162.0, 2026-11-25 [F] | Official, huge [F] | Verbose, large compile times; needed only for presigned URLs and explicit multipart control (CreateMultipartUpload/ListParts for resume) [B] | USE for presign + resumable multipart |
| Lightweight S3 | rust-s3 | 0.38.0, 2026-10-04 [F] | 11M downloads [F]; 0.x | Less rigorous than the AWS SDK [B] | skip |
| Hashing | blake3 | 1.8.7, 2026-08-20 [F] | Excellent, SIMD, 239M [F] | none | USE |
| Verified streaming | bao | 0.13.1, 2025-04-07 [F] | Niche (222K) [F]; by BLAKE3 authors; stale-ish | Not needed for v1; useful for ranged verified reads [B] | USE later if range reads are needed |
| CDC chunking | fastcdc | 5.0.0, 2026-08-22 [F] | 3M downloads [F]; correct v2016/v2020 implementations [B] | Chunk-size tuning, dedupe across versions, async streaming adapter [B] | WRAP |
| CAS + manifest layer | none found [B] | | | Chunk upload with HEAD-before-PUT dedupe, manifest format (file -> ordered chunk hashes, size, mode), refcount/GC, resumable upload state, per-tenant namespaces, quotas, presigned download, verify-on-read | BUILD (`cas` + `manifest`, ~4-6 kLOC) |
| Git vs storage no-overlap | Rule: Git tracks only a small pointer file (`*.blobref`: hash, size, manifest id); big payload lives only in CAS. A `.gitattributes` pattern or size threshold decides; a pre-push check in the proxy rejects blobs above N MB [B] | | | Pointer format spec, clean/smudge or explicit tool-call materialise step, GC reachability from Git history [B] | BUILD (part of `manifest`); consider compat with git-lfs pointer format [B]. Do not run git-lfs server. |
| Mount as folder | FUSE: fuser 0.19.0, 2026-11-20 [F] (Linux, macFUSE) ; fuse3 0.10.0 [F]; NFS loopback alternative: nfsserve 0.11.0, 2026-04-01 [F]; WinFsp via `winfsp` bindings [B] | | fuser mature on Linux; macFUSE needs kext/system-extension approval and licensing [B]; WinFsp needs install, separate API [B]; three different failure modes | Strong recommendation [B]: v1 uses explicit tool calls (`fetch`, `materialize`, `put`) plus a plain local cache directory; defer mounts. If needed later, NFS-loopback (nfsserve) avoids kernel extensions on macOS | tool calls: BUILD in `cas-client`; mount: DEFER |

---
## 4. Broker persistence

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| SQL access | sqlx | 0.9.1, 2026-11-18 [F] | 200M downloads [F]; async, compile-time checked queries, SQLite + Postgres [B] | One code path for both DBs needs `Any` or two query sets; SQLite writer concurrency (single writer, WAL) [B] | USE |
| Alt | rusqlite 0.43.0, 2026-11-15 [F] | sync, very mature [B] | | use if SQLite-only and want simplicity |
| Embedded KV | redb 5.0.0, 2026-11-18 [F]; fjall 3.1.13, 2026-10-25 [F]; sled 0.34.7, 2024-10-11 [F] (stale, avoid) | redb stable file format since 1.0 [B] | no SQL, no replication story | not as the primary store |
| Migrations | sqlx migrate (sqlx-cli 0.9.1 [F]); refinery 0.10.0, 2026-10-02 [F] | | | USE sqlx migrate, embedded with `sqlx::migrate!` |
| Event sourcing | cqrs-es 0.5.0, 2025-12-30 [F] (190K downloads [F]); disintegrate 4.0.0, 2026-02-02 [F] (30K [F]) | Small ecosystems [B] | Few users; opinionated aggregates [B] | Our needs are an append-only `events` table with `(stream_id, seq)` unique, outbox, projections; about 500 lines. BUILD (`eventlog`) over sqlx |
| Job queue | apalis 1.2.0, 2026-11-14 [F] | | maybe | prefer a Postgres/SQLite `jobs` table with `SKIP LOCKED`/lease columns in `eventlog` [B] | decide later |
| SQLite replication | Litestream (Go binary, external) [B]; LiteFS [B] | | Works as sidecar; no Rust crate needed. Note: single-region, async, RPO seconds [B] | none to build | USE as sidecar; plan Postgres for multi-tenant/HA |
| Multi-tenant later | Postgres with `tenant_id` columns + row-level security [B] | | | Plan `tenant_id` in every table and every event from day 1 | design now, cost near zero |

Recommendation: SQLite (WAL) + sqlx + Litestream for single-box MVP, schema compatible with Postgres (avoid SQLite-only types, use TEXT ULIDs, JSON as TEXT/JSONB via abstraction). Event log is source of truth, projections are rebuildable.

---
## 5. Broker web app

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| HTTP framework | axum | 0.8.9, 2026-04-14 [F] | 624M downloads [F]; Tokio team [B]; SSE (`axum::response::sse`) and WebSocket (`axum::extract::ws`) built in [B] | none | USE |
| Middleware | tower 0.5.3 [F], tower-http 0.7.1, 2026-08-31 [F] | | | | USE |
| TLS | tokio-rustls 0.26.6 [F] (or terminate at proxy) | | | | USE |
| Sessions | tower-sessions 0.15.0, 2026-02-01 [F]; axum-login 0.19.0, 2026-11-21 [F] | 1.7M downloads for axum-login [F]; pre-1.0 [B] | | session store on sqlx; CSRF for cookie auth [B] | WRAP |
| Passkeys | webauthn-rs 0.6.2, 2026-10-31 [F] | 10M downloads [F]; Kanidm project, passed FIDO conformance [B] | | ceremony state storage, recovery flow, UX | USE |
| OIDC / OAuth | openidconnect 4.1.0, 2026-10-31 [F]; oauth2 5.0.0, 2025-01-21 [F] | | | | USE for enterprise SSO later |
| Streaming | SSE for broker -> browser events (simple, proxies well, auto-reconnect with `Last-Event-ID` over our event log); WebSocket for terminal and worker control [B] | | | resume cursor semantics: BUILD in `eventlog` stream API | USE |
| Web UI (choice) | Recommended: htmx + askama 0.16.1 (2026-09-04 [F]) with axum-htmx 0.8.1 [F], or a small TypeScript SPA (Vite) for the interactive pieces; maud 0.27.0, 2025-02-02 [F] is the alternative template engine | Leptos 0.8.23, 2026-10-31 [F]; Dioxus 0.7.10, 2026-10-16 [F]; Yew 0.23.0, 2026-03-10 [F] | Leptos is the strongest Rust full-stack option (SSR + hydrate) [B] but requires wasm toolchain, long compile, small component ecosystem; no mature table/virtual-list/terminal widgets [B] | | For a live agent/terminal dashboard, a TypeScript SPA (e.g. React/Svelte) has far richer components; htmx fits CRUD/admin screens. Verdict: USE htmx+askama for admin, TS SPA for the live console; avoid Leptos/Dioxus/Yew for v1 [B opinion]. Type sharing: ts-rs 12.0.1 [F] or utoipa 6.0.0 [F] OpenAPI generation |
| Embedding assets | rust-embed 8.14.0, 2026-11-11 [F]; include_dir 0.7.4, 2024-06-17 [F] (stale) | | | cache headers, ETag, SPA fallback | USE rust-embed + small handler |
| Browser terminal | xterm.js (JS) over WebSocket [B] | | | PTY host: portable-pty 0.9.0, 2025-02-11 [F] (WezTerm), or alacritty_terminal 0.26.0 [F] for server-side screen state; relay worker PTY to browser via broker with backpressure and resize messages; recording/replay (asciicast) [B] | WRAP: `term-relay` crate (~1.5 kLOC) |

---
## 6. Worker machine app

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| Tray + window | tauri 2.12.7, 2026-11-18 [F] (uses tao 0.38.0 [F] + wry 0.58.2, 2026-11-26 [F] + tray-icon 0.27.0, 2026-11-25 [F]) | 48M downloads [F]; v2 stable [B] | Needs a web frontend (OK, we have a TS SPA); bundle size small | Lighter option: tray-icon + tao/winit (winit 0.30.13 [F]) + wry directly if only a menu and a small panel are needed | USE tauri for tray window; keep daemon as separate headless process |
| CLI | clap 4.6.10, 2026-11-24 [F] | | | | USE |
| dioxus-desktop | exists; Dioxus churn, no advantage over tauri here [B] | | | | skip |
| Service install | service-manager 0.11.0, 2026-02-18 [F] (launchd, systemd, WinSW/sc, rc.d) [B]; windows-service 0.8.1, 2026-05-08 [F] | service-manager 660K downloads [F], modest community [B] | Per-user vs system scope (LaunchAgent vs LaunchDaemon; systemd `--user` + linger), Windows service dispatcher integration (needs windows-service inside the binary), sleep/wake hooks, crash-restart policies [B] | WRAP: `svc-install` crate with our own unit templates, `install/uninstall/status` verbs |
| Auto-update | tauri-plugin-updater 2.14.1, 2026-10-28 [F] (for the GUI); self_update 1.3.3, 2026-10-27 [F] (for CLI/daemon) | | self_update has no signature-verification story by default beyond zipsign [B]; staged update with rollback and service restart is not provided [B] | BUILD small `updater` (about 1 kLOC): signed manifest (minisign/ed25519), download, verify, atomic swap (`self-replace` [B]), restart service, rollback on failed health check, channels |
| Release tooling | cargo-dist 0.34.0, 2026-11-02 [F] | 193K downloads [F]; generates installers (shell/powershell/msi/homebrew), GitHub Actions workflow [B] | Signing/notarization hooks are partial [B]; macOS notarization often needs custom steps | USE with extra CI steps |
| Signing | macOS: Developer ID + `notarytool` / `codesign` (Apple tools); rcodesign (apple-codesign) lets Linux CI sign and notarize [B]. Windows: Azure Trusted Signing or EV cert via `signtool`/`osslsigncode` [B] | | Costs money, accounts, lead time (Apple dev program, Windows cert vetting) [B] | CI scripts only | USE (not code) |
| Cross-compile | cargo-zigbuild 0.24.1, 2026-11-04 [F]; cargo-xwin 0.24.2, 2026-11-26 [F]; cross 0.2.5, 2023-02-04 [F] (stale release, but git main moves [B]) | | macOS targets from Linux hit SDK licensing; Tauri GUI builds are best done on native runners [B] | Use native GitHub runners per OS for release; zigbuild only for Linux glibc targeting | USE |
| One-line installer | cargo-dist shell/PowerShell installers, or own `curl | sh` script [B] | | | verify checksum + signature | USE (generated) |
| Reproducible builds | Pin toolchain (`rust-toolchain.toml`), `--locked`, `SOURCE_DATE_EPOCH`, `--remap-path-prefix`, vendor deps; cargo-auditable for SBOM [B] | | Bit-for-bit on macOS/Windows with signing is not realistic [B] | Aim for reproducible Linux artifacts only | USE practices |

---
## 7. Observability and testing

| Need | Best option | Version / last release | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| Logging/tracing | tracing 0.1.44, 2025-12-18 [F] + tracing-subscriber [B] | 1.1B downloads [F] | | Span-context propagation across broker -> worker (carry W3C `traceparent` in protocol messages) [B] | USE |
| OpenTelemetry | opentelemetry 0.33.1, 2026-10-09 [F] + tracing-opentelemetry 0.34.0, 2026-09-23 [F] + opentelemetry-otlp [B] | pre-1.0, breaking changes each release; versions must match [B] | | pin all otel crates in workspace deps | USE |
| Metrics | metrics 0.24.6, 2026-05-13 [F] + metrics-exporter-prometheus 0.18.3, 2026-04-30 [F]; or OTel metrics | | | | USE |
| Deterministic network simulation | turmoil 0.7.2, 2026-04-24 [F] (Tokio team): simulated hosts, partitions, repair, message loss, with Tokio virtual time [B]. madsim 0.2.34, 2025-10-11 [F]: whole-runtime deterministic simulator, replaces tokio via cfg, used by RisingWave [B] | | turmoil needs code to use its `turmoil::net` types or a cfg shim; no real kernel/process-sleep model. madsim covers time/net/fs but needs cfg-swapped deps (tokio, tonic) and lags [B] | Sleep/wake modelling: no crate simulates laptop suspend (clock jump while TCP sockets silently die) [B] | WRAP: abstract `Clock`, `Transport`; run protocol under turmoil; add a `SimWake` fault (advance clock N min and drop all connections) in `simtest` crate (~1 kLOC) |
| Concurrency model checking | loom 0.7.3, 2026-11-08 [F]; shuttle 0.9.10, 2026-11-05 [F] | | loom exhaustive but small scope; shuttle randomised, scales better [B] | | USE shuttle for broker scheduler/state machines; loom only for tiny lock-free pieces |
| Property/fault testing | proptest, wiremock, testcontainers, insta, cargo-nextest [B, versions not fetched] | | | | USE |
| Integration harness | Spawn broker in-process with temp SQLite, fake GitHub (wiremock or own axum stub), fake worker via `worker-core` with injected `Clock/Transport` [B] | | | Fake GitHub server implementing token mint, git smart-HTTP and webhooks | BUILD `fake-forge` (~1.5 kLOC), reused in CI |

---
## 8. Recommended crate stack (workspace.dependencies)

tokio, axum 0.8, tower, tower-http, hyper 1.x, reqwest 0.13 (rustls), serde/serde_json, sqlx 0.9 (sqlite + postgres), jsonwebtoken 12, hmac+sha2+subtle, octocrab 0.54 (behind our trait), gix 0.91 (reads) + gix-credentials + system `git`, object_store 0.14 + aws-sdk-s3 (presign/multipart), blake3, fastcdc 5, rust-embed, askama + axum-htmx, tower-sessions + axum-login, webauthn-rs, tauri 2 + tray-icon, clap 4, service-manager + windows-service, self_update (or own updater), tracing + tracing-opentelemetry + opentelemetry 0.33 (pinned together), metrics-exporter-prometheus, turmoil, shuttle, proptest, wiremock, cargo-dist, cargo-nextest, cargo-deny.

## 9. Proposed Cargo workspace

```
Cargo.toml (workspace, shared [workspace.dependencies], resolver = "2")
crates/
  proto/          wire types, IDs (ULID), errors, traceparent; no I/O. shared by all
  eventlog/       append-only event store + projections + outbox over sqlx (SQLite/Postgres); tenant_id everywhere
  forge/          ForgeProvider trait + common types (PR, check, webhook event)
  forge-github/   GitHub App: JWT, token cache, scoped tokens, REST/GraphQL, rate budget, webhook verify, merge queue
  forge-gitlab/   (later)  forge-forgejo/ (later)
  git-ops/        subprocess git runner, worktree lifecycle, sparse/partial clone, gix read helpers
  git-proxy/      smart-HTTP reverse proxy, ref policy, token injection, audit
  git-credential/ binary: git credential helper talking to local worker daemon
  cas/            chunker (fastcdc+blake3), object_store backend, resumable multipart, GC
  manifest/       manifest + pointer file format, Git/CAS no-overlap rules
  term-relay/     PTY host + WebSocket relay + replay
  broker-core/    scheduler, task state machines, worker registry, policy (pure logic, simulatable)
  broker-web/     axum app: API, SSE/WS, auth, passkeys, htmx admin, embedded SPA
  worker-core/    agent runner, sandbox, job execution; Clock/Transport traits
  worker-daemon/  binary: service entry points (launchd/systemd/windows-service), local IPC
  worker-tray/    tauri app (menu bar + panel)
  worker-cli/     clap CLI (shares worker-core client)
  svc-install/    cross-OS service install/uninstall
  updater/        signed self-update with rollback
  telemetry/      tracing/otel/metrics init
  simtest/        turmoil/shuttle harness, SimWake faults
  fake-forge/     fake GitHub for tests
  xtask/          release, signing, packaging glue
web/              TypeScript SPA (Vite), built into broker-web assets
```
Boundary rules: `proto`, `broker-core`, `worker-core`, `cas`, `manifest` have no direct network/clock access (traits injected) so `simtest` can drive them. `forge-*` and `git-proxy` are the only crates that hold forge credentials; workers never depend on them.

## 10. Tools to build, ranked by risk (highest first)

1. git-proxy (high security, protocol risk). Smart-HTTP reverse proxy between workers and GitHub: authenticates the worker, maps it to a repo/task grant, injects a short-lived installation token, parses receive-pack pkt-lines to enforce ref allow-list and block force-push/large objects, streams both directions without buffering, logs audit events. Size about 2-3 kLOC plus a conformance suite against real git clients. [B]
2. cas + manifest (data-integrity risk). Content-addressed chunk store over S3 with fastcdc chunking, blake3 ids, HEAD-before-PUT dedupe, resumable multipart state in the event log, manifests and Git pointer files, mark-and-sweep GC reachable from Git history, per-tenant quotas, presigned download. Size about 4-6 kLOC. [B]
3. simtest sleep/wake fault harness (correctness risk, enables all reliability claims). Abstract Clock and Transport traits, run broker+worker under turmoil, inject partitions, process kill, and a SimWake fault that jumps virtual time and kills sockets silently; shuttle for scheduler interleavings; seed-replayable failures. Size about 1-1.5 kLOC plus trait refactors. [B]
4. forge-github (`gh-app`, probot-like layer) (operational risk). Webhook router with signature check and delivery dedupe, redelivery of missed events, per-installation token cache scoped per repo/permissions, points-based rate budget plus concurrency cap plus `Retry-After` handling, content-creation queue (80/min), merge-queue enqueue via GraphQL and `merge_group` handling, ForgeProvider impl. Wraps octocrab and raw GraphQL. Size about 3-4 kLOC. [B]
5. updater (security risk, bricking risk). Signed manifest (ed25519/minisign), channels, download+verify, atomic swap, service restart, health-check rollback; plus Tauri updater for the tray app. Size about 1 kLOC. [B]
6. eventlog (design risk, moderate size). Append-only streams, optimistic concurrency, projections, outbox, SSE resume cursors, SQLite/Postgres parity. Size about 1-2 kLOC. [B]
7. term-relay (UX risk). PTY host, WebSocket framing, backpressure, resize, replay recording, xterm.js client glue. Size about 1.5 kLOC. [B]
8. svc-install (platform-matrix risk). Wrapper over service-manager and windows-service with per-user/system modes, templates, status, upgrade-in-place. Size about 0.8 kLOC. [B]
9. git-credential helper and git-ops worktree manager (low risk). Each about 300-800 LOC. [B]
10. fake-forge (test support). About 1.5 kLOC. [B]

Defer: FUSE/macFUSE/WinFsp mount (high platform risk, low v1 value; start with explicit tool calls); GitLab/Forgejo providers; Leptos/Dioxus UI.

## 11. Real gaps (summary)
No Rust probot framework; no CAS/manifest layer; no Git smart-HTTP policy proxy; no sleep/wake simulation; no signed updater with rollback; service-manager and cargo-dist need wrapping. Everything else exists and is mature enough. Biggest unverified items to spike first: gix push/sparse support (assumed insufficient), octocrab coverage of checks and merge-queue endpoints, GraphQL `enqueuePullRequest` availability for GitHub Apps, and Windows/macOS signing logistics.
