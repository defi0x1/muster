# Rust security backbone: crate and tool research (as of 2026-11-26)

Tags: [F] fetched (crates.io API / GitHub API / page fetched this session), [S] search snippet, [B] background knowledge, NOT verified this session.
All "version / last release" values are crates.io `max_stable_version` + `updated_at` [F]. Stars and "pushed" are GitHub API [F]. Audit status, API quirks and design claims are [B] unless tagged otherwise. Web search was not used; evidence is from crates.io + GitHub APIs and WebFetch of repo READMEs. Treat every [B] as "verify before committing".

Verdict key: USE / THIN = USE WITH A THIN WRAPPER / BUILD.

---------------------------------------------------------------------
## (a) Vault: encryption at rest, leases, KMS/HSM, self-host

### a1. Primitives and encryption libraries

| Option | Version / last release | Maturity | Missing / caveats | Verdict |
|---|---|---|---|---|
| RustCrypto `aes-gcm` | 0.11.1, 2026-08-21 [F]; 228M dl [F] | Very widely used; NCC audit of AES-GCM/ChaCha20-Poly1305 in 2020 [B] | Nonce management is yours (96-bit random nonce limit ~2^32 msgs per key); no key hierarchy | USE (via envelope wrapper) |
| RustCrypto `chacha20poly1305` (XChaCha20) | 0.11.0, 2026-08-05 [F]; 124M dl [F] | Same org, same audit [B] | XChaCha gives 192-bit random nonces, safer for a vault with many writes under one key | USE. Prefer XChaCha20-Poly1305 for the DEK layer |
| `ring` | 0.17.14, 2025-03-11 [F]; 4.1k stars, pushed 2026-11-07 [F] | Very mature, BoringSSL-derived [B] | Release cadence slow (last stable 8 months ago) [F]; no FIPS; no KMS/HSM | USE only if already a dep (rustls). Not required |
| `aws-lc-rs` | 1.19.0, 2026-10-28 [F]; 680 stars [F] | AWS-LC has FIPS 140-3 validated module [B]; ring-compatible API | C build deps (cmake/Go for FIPS builds) [B] | USE if FIPS is a customer requirement; otherwise RustCrypto |
| `orion` | 0.18.1, 2026-10-29 [F]; 724 stars [F] | Pure Rust, misuse-resistant API, but single maintainer, no audit [B] | No ecosystem integration | Skip (no advantage over RustCrypto) |
| `tink-core` (tink-rust) | 0.3.0, 2024-11-28 [F]; 95 stars, pushed 2026-05-28 [F] | Unofficial Rust port by Google-adjacent Project Oak; not an official Tink language [B] | Stale releases, small community; its value is keyset rotation + KMS-envelope AEAD | Skip; copy its keyset-rotation idea |
| `age` / `rage` | 0.12.1, 2026-07-14 [F]; rage 3.7k stars, pushed 2026-11-24 [F] | Active; age format is stable [B]. OpenAI codex-rs uses `age` scrypt for its local secrets file (`local.age`) [F] | Not a key hierarchy; whole-file encryption, no per-record rotation; scrypt passphrase UX | USE for backup/export and "sealed file with operator passphrase". Not for hot-path record encryption |
| `hpke` / `hpke-rs` | 0.15.2, 2026-11-26 [F] / 0.8.1, 2026-11-19 [F] | Active | n/a | USE for sealing leases to a specific worker public key (see leases) |
| `argon2` / `hkdf` | 0.6.0 / 0.13.0 [F] | RustCrypto | n/a | USE (passphrase -> KEK; KEK -> subkeys) |

Envelope encryption pattern (recommended) [B]: root KEK (passphrase-derived, or KMS/HSM key, or TPM/Keychain-held) wraps a data-encryption key (DEK) per record class; each record is XChaCha20-Poly1305 encrypted with associated data = (record id, tenant, type, key version) so ciphertext cannot be swapped between rows. Store `kek_id + wrapped_dek + nonce + ct`. Rotation = rewrap DEKs, not re-encrypt records.

### a2. Unseal, secret sharing, external vaults, KMS, HSM

| Need | Best option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|---|
| Shamir split of root key (optional multi-operator unseal) | `vsss-rs` | 6.0.1, 2026-11-24 [F]; 93 stars [F] | Active, single maintainer, unaudited [B] | n/a | USE (or `blahaj` 0.7.0, 2026-10-14 [F], a maintained fork of `sharks`) |
| Shamir (older) | `sharks` | 0.5.0, 2021-03-14 [F] | Abandoned; had a known bias/RNG-misuse issue in early versions [B] | | Avoid |
| External vault | OpenBao (MPL-2.0, 9.2k stars, pushed 2026-11-26 [F]) via `vaultrs` | 0.8.0, 2026-03-17 [F]; 164 stars [F] | OpenBao is a Linux-Foundation fork of Vault [B]; vaultrs is a single-maintainer client, KV/PKI/transit/AWS/Kubernetes auth [B] | OpenBao is a Go server: heavy for "self-hostable by one person"; no Rust-native lease model fits our worker-lease semantics (GitHub App installation tokens, provider OAuth refresh) | OPTIONAL BACKEND behind a trait. Do not make it the default |
| OS keystore for broker KEK on dev machines | `keyring` | 4.2.0, 2026-08-29 [F]; 786 stars [F] | Active (moved to open-source-cooperative org) [F] | Not for headless servers; Linux needs Secret Service/DBus; codex-rs pins keyring 3.6 [F] so 4.x is a breaking change | USE for personal broker; not for server |
| macOS Keychain / Secure Enclave | `security-framework` | 3.7.0, 2026-02-20 [F]; 471M dl [F] | Mature | Secure Enclave key use is limited/awkward [B] | USE when needed |
| AWS KMS | `aws-sdk-kms` | 1.134.0, 2026-11-25 [F] | Official AWS SDK | Large dep tree | USE (Encrypt/Decrypt/GenerateDataKey for KEK; or Sign for audit checkpoints) |
| GCP KMS | `gcloud-sdk` 0.34.0, 2026-11-16 [F] (generic gRPC), vs `google-cloud-kms` 0.6.0, 2024-11-26 [F] | gcloud-sdk active; the other is stale | Not official Google Rust SDK on this path [B] | THIN (wrap gcloud-sdk) |
| Azure Key Vault | `azure_security_keyvault_keys` | 1.0.1, 2026-11-19 [F] | Official SDK, hit 1.0 | | USE |
| PKCS#11 HSM | `cryptoki` | 0.12.1, 2026-09-16 [F] | Parallaxsecond project, active [F] | Vendor module quirks | USE |
| YubiHSM | `yubihsm` | 0.42.1, 2023-08-15 [F] | Stale | | THIN or skip; use PKCS#11 |
| TPM 2.0 | `tss-esapi` | 7.7.0, 2026-10-09 [F] | Active | C lib dep | OPTIONAL |
| GitHub App JWT/token | `jsonwebtoken` 12.0.0, 2026-11-13 [F]; `octocrab` 0.54.9, 2026-10-31 [F] | Active | RS256 signing must be done inside KMS/HSM if the key must never leave it (GitHub App keys are RSA) | THIN |
| Provider OAuth refresh | `oauth2` 5.0.0, 2025-01-21 [F]; `openidconnect` 4.1.0 [F] | Mature client library | No multi-provider session store, no refresh scheduler, no rotation-reuse handling | THIN |
| Storage for vault records | `rusqlite` 0.43.0 [F] (or `redb` 5.0.0 [F]); `sled` last 0.34.7 2024 [F] is stale | | Whole-DB encryption not provided; encrypt at the field level with AAD | USE rusqlite + field-level AEAD (WAL, survives restarts) |

### a3. In-memory secret handling (item e)

| Need | Best option | Version / date | Notes / missing | Verdict |
|---|---|---|---|---|
| Wipe on drop | `zeroize` | 1.9.2, 2026-11-17 [F]; 935M dl [F] | Does not cover copies made by moves/reallocs (Vec growth), registers, stack spills [B] | USE |
| Secret wrapper | `secrecy` | 0.10.3, 2024-10-09 [F]; 215M dl [F] | Debug redaction + zeroize-on-drop; no mlock [B] | USE |
| mlock / guard pages / protected allocator | `memsec` 0.7.0, 2024-06-06 [F]; `region` 4.0.2, 2026-11-19 [F] | `memsec` provides mlock, mprotect, guarded alloc but is lightly maintained [F][B]; `region` is a clean mlock/mprotect wrapper | THIN: `region`/`libc::mlock` + our own `SecretBuf` |
| Core dumps | codex-rs `process-hardening` crate does `prctl(PR_SET_DUMPABLE,0)` on Linux, `ptrace(PT_DENY_ATTACH)` on macOS, `setrlimit(RLIMIT_CORE,0)`, and strips `LD_*`/`DYLD_*` env at pre-main [F] | Apache-2.0, in-tree (not published to crates.io as far as checked) | Windows branch is a stub in that file [F] (only a function header seen) | BUILD our own ~150 lines modelled on it |
| memfd | `memfd` crate / `libc::memfd_create` | [B] | Use `MFD_CLOEXEC` + `F_SEAL_*`; pass secrets to child via memfd or inherited pipe, never env or argv | THIN |
| Swap avoidance | mlock + encrypted swap guidance | [B] | mlock is limited by `RLIMIT_MEMLOCK` (64 KB default on some Linux, unprivileged); macOS has no reliable guarantee; Windows `VirtualLock` working-set caps | Document as best effort |

What is missing: nothing in the ecosystem ties these into one "SecretBuf" (mlocked, guard-paged, dumpable off, zeroized, no Clone/Debug/Serialize, fd-passing for child processes).

### a4. Verdict for the vault itself: BUILD OUR OWN (on the crates above)
No Rust crate provides a vault with leases, renewal, revocation and restart survival. `vaultrs` is only a client of Vault/OpenBao. Tool to build: `broker-vault`, ~3-5k lines. Components: (1) `KeyProvider` trait with backends passphrase(argon2id)/OS keyring/AWS KMS/GCP/Azure/PKCS#11/OpenBao-transit; (2) envelope-encrypted record store in SQLite with AAD binding and key versioning; (3) secret type registry: GitHub App key (never exported; signs JWT in-process or in KMS), provider session with refresh-token rotation and single-flight refresh, reuse detection; (4) lease manager: lease row = (id, subject worker, secret ref, scope, ttl, max_ttl, status), issued as a derived short-lived credential (installation token, access token) or HPKE-sealed blob to the worker's public key, with renew/revoke/revoke-by-prefix, expiry sweeper that is idempotent after restart (leases persisted; on boot, reconcile and revoke upstream what expired); (5) seal/unseal state machine with optional Shamir via `vsss-rs`; (6) every operation emits an audit event (see c).

---------------------------------------------------------------------
## (b) Policy engine

| Option | Version / date | Maturity | Missing for our case | Verdict |
|---|---|---|---|---|
| `cedar-policy` | 4.15.0, 2026-11-16 [F]; 1.9k stars, pushed 2026-11-25 [F]; Apache-2.0 [F] | Rust-native, AWS-backed, schema validator, designed for automated reasoning (`cedar-policy-symcc`) [F]. Default-deny, forbid-overrides-permit [B] | No built-in approvals/obligations (README says nothing on them [F]); no stateful conditions (rate, time since approval) beyond context you pass in; no audit-decision log | USE WITH A THIN WRAPPER (recommended) |
| `regorus` (Rego in Rust) | 0.15.0, 2026-11-09 [F]; 376 stars [F]; license reported as NOASSERTION by GitHub API [F] | "Mostly compliant with OPA v1.2.0"; some builtins missing (`globsmatch`, `jwt*`, `netcidr*`), crypto builtins unsupported by design [F]; much faster than OPA per own benchmark [F]; no_std [F] | Pre-1.0; no formal schema typing; Rego is harder for one-person self-hosters | Second choice, only if users already have Rego |
| `casbin` (casbin-rs) | 2.20.0, 2026-02-04 [F]; 1.2k stars [F] | RBAC/ABAC model files | Weak on attributes + labels + analysis; policies are CSV-ish | Skip |
| `oso` | 0.27.3, 2024-01-13 [F]; repo ARCHIVED (pushed 2026-10-22) [F] | Library deprecated by vendor [B] | Dead | Do not use |

Approvals: Cedar is a pure decision function. Model human approval as an input: broker first evaluates policy with context `{approved_by, approval_id, approval_age}`; a `Decision::Deny` whose diagnostics match a policy annotated `@needs_approval("...")` becomes `Pending` and creates an approval request. Cedar annotations plus `Response.diagnostics().reason()` make this feasible [B].

Verdict: USE cedar-policy WITH A THIN WRAPPER, plus BUILD `policy-gate` (~1.5-2.5k lines): entity model (User, Agent, Machine with labels such as `prod-db`, `vpn:corp`, Action = `call_peer`, `term:read`, `term:exec:<allowlist-id>`), baseline policies (read-only terminal default, forbid exec unless allowlisted action), tri-state decision (Allow / Deny / NeedsApproval), approval queue with expiry, single-use or time-boxed approval grants bound to (session, machine, command hash), decision log emitted to the audit chain (policy version hash + request + decision), policy hot-reload with schema validation and a dry-run/test harness. Evaluate on the broker only; workers get signed, short-lived "decision tokens" for the specific session.

---------------------------------------------------------------------
## (c) Append-only tamper-evident audit log

| Option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|
| Hash chain + signed checkpoints (own) | n/a | Simple, auditable, ~500-1500 lines | Single-writer trust: a compromised broker can rewrite the entire chain unless checkpoints are externally anchored/witnessed | BUILD (recommended core) |
| `ct-merkle` | 0.3.0, 2026-05-23 [F]; 41 stars [F] | Small crate for RFC 6962-style tree, inclusion/consistency proofs [B] | Not a log server, no storage; licence unclear in API (NOASSERTION) [F] | USE as the proof layer inside our log (optional) |
| `rs_merkle` | 1.5.0, 2025-02-24 [F] | Generic Merkle tree, in-memory-oriented [B] | No consistency proofs in the RFC 6962 sense [B] | Skip |
| `merkle-tree` | 0.1.0, 2017 [F] | Dead | | Avoid |
| Tessera (Go) | 263 stars, pushed 2026-11-25 [F] | "Production ready since Beta" [F]; GCP/AWS/POSIX storage; tlog-tiles; C2SP witness protocol [F] | Go, not Rust; POSIX driver exists, but running it adds a second runtime [F] | Reference design; optional external log |
| Trillian (Go) | 3.8k stars, pushed 2026-11-18 [F] | Older generation; Tessera is its successor [B] | Needs DB, heavy | Skip |
| Sigstore Rekor / `rekor-tiles` | rekor 1.2k stars [F]; rekor-tiles 54 stars [F]; Rust client crate `sigstore` 0.15.1, 2026-11-22 [F] | Public good instance is for software-supply-chain signatures [B] | Wrong data (public, not private audit); not meant for per-task events [B] | Only for anchoring (publishing checkpoints), optional |
| `tlog_tiles` (Cloudflare azul) | 0.2.0, 2025-04-18 [F]; azul = "tiled transparency logs libraries" [F] | Rust, tlog-tiles checkpoint/tile types, young | Library, early | Evaluate; could supply checkpoint format (C2SP signed-note) |
| immudb | 9k stars, pushed 2026-11-20 [F] | Go DB with verifiable history [B] | Separate server; not embeddable in Rust | Alternative backend only |

Verdict: BUILD OUR OWN `audit-log` (~1.5-3k lines): append-only SQLite/segment files; each entry = canonical CBOR/JSON (RFC 8785) event with `prev_hash`, `seq`, `ts`, `actor`, `kind` (task / model_call / peer_call / terminal_session / policy_decision / vault_op), payload digests (log hashes and optionally encrypted payload references, not raw prompts); Ed25519 (`ed25519-dalek` 3.0.0, 2026-07-06 [F]) signature over a periodic checkpoint (tree head = Merkle root via `ct-merkle` for inclusion + consistency proofs, so export of a slice can be verified without the whole log); checkpoints anchored outside the broker (second machine witness, a git tag in the user's repo, S3 object lock, or a C2SP witness); a standalone `audit-verify` CLI; export to JSONL/OTel with proofs; terminal sessions recorded as asciicast chunks hashed into the chain; signing key kept in KMS/HSM when available. Without external anchoring this is tamper-evident only against non-broker attackers.

---------------------------------------------------------------------
## (d) Sandboxing agent processes on personal machines

### d1. Prior art (read these before designing)

| Project | State | What it does | Take-away |
|---|---|---|---|
| OpenAI `codex-rs` (openai/codex, Apache-2.0, 136k stars, pushed 2026-11-26) [F] | Workspace contains `sandboxing`, `linux-sandbox`, `windows-sandbox-rs`, `network-proxy`, `process-hardening`, `execpolicy`, `secrets`, `keyring-store`, `bwrap`, `mxc-sandbox` crates [F] | macOS: shells to `/usr/bin/sandbox-exec` (absolute path to avoid PATH hijack) with SBPL policy files (`seatbelt_base_policy.sbpl`, `seatbelt_network_policy.sbpl`) [F]. Linux: bwrap (vendored/bundled) + `landlock` 0.4.4 + `seccompiler` 0.5.0 [F], network namespace with managed TCP/relay to a proxy [F]. Windows: restricted tokens, ACLs, WFP firewall filters, a provisioning service, DPAPI, ConPTY [F]. `network-proxy` has domain matcher, MITM, SOCKS5, credential broker and secret substitution [F] | Best Rust prior art for all three OSes. Not published as reusable crates on crates.io as far as seen; vendor/fork (Apache-2.0) and track upstream. Windows implementation is large (dozens of files [F]) which shows the true cost |
| Anthropic `sandbox-runtime` (srt) (Apache-2.0, 7.3k stars, pushed 2026-11-13) [F] | TypeScript/Node, beta research preview [F] | macOS Seatbelt via `sandbox-exec` with generated profiles; Linux bubblewrap + removed net namespace + socat relay to host proxies over Unix sockets + seccomp to block Unix sockets (x64/arm64); Windows alpha: dedicated `srt-sandbox` local user, WFP egress fence keyed to its SID, write-restricted token, NTFS ACEs [F]. Network = allow-only domains via HTTP and SOCKS5 proxies; resolved-address check drops loopback/link-local/metadata IPs [F]. Writes allow-only, reads deny-then-allow [F] | Same architecture as codex. Documented gaps: Linux glob limits, not-yet-existing denyRead paths hide nothing, Ubuntu 24.04 AppArmor userns restriction, Windows Schannel tools fail, token-switching bypass [F] |
| Apple Seatbelt / `sandbox-exec` | Deprecated in man page but still used by both vendors [B] | SBPL profiles | No public stability guarantee; breaks silently across macOS releases [B] |

### d2. Crates and runtimes

| Option | Version / date | Maturity | Missing | Verdict |
|---|---|---|---|---|
| `landlock` | 0.4.8, 2026-11-20 [F]; 22.7M dl; 352 stars; official landlock-lsm org [F] | Actively maintained, best-effort ABI negotiation [B] | FS (and TCP bind/connect on ABI >= 4 [B]) only; no UDP/DNS control; needs kernel >= 5.13 (net rules >= 6.7) [B]; not usable in WSL1; per-thread/process, irreversible | USE |
| `seccompiler` | 0.5.0, 2025-03-07 [F]; 33M dl [F] | rust-vmm project (Firecracker lineage), 126 stars, pushed 2026-08-18 [F] | BPF only; you author the syscall list. Used by codex [F] | USE |
| `libseccomp` | 0.4.0, 2025-04-05 [F] | Bindings to C lib | C dep | Prefer seccompiler |
| `extrasafe` | 0.5.1, 2024-04-16 [F]; 267 stars; pushed 2024-07-13 [F] | seccomp + Landlock + userns "Isolate", x86_64 only [F] | Stale, x86_64 only | Skip; read for ruleset ideas |
| `birdcage` (phylum) | 0.8.1, 2024-04-19 [F]; repo ARCHIVED 2026-07-06 [F] | Linux namespaces + macOS `sandbox_init`; fs+network only [F] | Dead | Do not use |
| `gaol` (servo) | 0.2.1, 2019-10-16 [F]; pushed 2024-12 [F] | Chrome-style Linux/macOS sandbox used by Servo | Dead | Do not use |
| `hakoniwa` | 1.8.1, 2026-11-08 [F]; 96 stars [F] | Linux-only unprivileged container-ish sandbox (namespaces, seccomp, landlock, cgroups) [B] | Single maintainer, small community, Linux-only | Candidate for Linux backend; evaluate vs bwrap. THIN |
| bubblewrap (C, external) | [B] | Battle-tested (Flatpak) | External binary; Ubuntu 24.04 userns AppArmor restriction; not on macOS/Windows | USE as external dependency on Linux (as both codex and srt do) |
| `libcontainer` (youki) | 0.8.0, 2026-11-23 [F]; youki 7.7k stars [F] | OCI runtime library in Rust | Needs root or rootless setup, OCI bundles: heavy for a per-session sandbox | Use only for a "container mode" |
| `wasmtime` | 51.0.0, 2026-11-20 [F]; 18.9k stars [F] | Excellent capability-based isolation (WASI), `cap-std` 4.0.3 [F] | Agents run arbitrary native tools (git, cargo, python); cannot run them | Use only for plugin/tool code we author, not for agent processes |
| Firecracker | 38k stars, pushed 2026-11-25 [F] | Strong isolation (KVM) | Linux+KVM only, no macOS, not for a personal laptop default | Optional "high isolation" tier on Linux servers |
| `libkrun` | 1.19.8, 2026-11-06 [F]; 3.0k stars [F]; `krun-sys` 1.10.1 [F] | Library microVM (KVM / Hypervisor.framework on macOS ARM) [B] | Low-level; small Rust-user base | Candidate microVM tier for macOS+Linux |
| Apple `container` / `containerization` | container: Apple silicon, macOS 26+ required, Swift, Apache-2.0, active development [F]; containerization 9.0k stars, pushed 2026-11-18 [F] | One lightweight Linux VM per container [F][B] | macOS 26+ and Apple silicon only; Swift not Rust (drive via CLI/XPC) | Optional macOS microVM tier |
| `windows-sys` | 0.61.2, 2025-10-06 [F] | Official bindings | AppContainer/restricted token plumbing is entirely ours | USE (raw API) |
| WSL2 | [B] | Real Linux kernel in a Hyper-V VM: Landlock/bwrap work if kernel >= 5.13 (WSL2 kernel is newer) [B] | Windows files via /mnt are an escape path: must restrict mounts | Treat as Linux target with mounts locked down |

### d3. Mechanism matrix per OS (what the sandbox must do: default-deny network with per-session allowlist, only the session worktree writable)

| OS | Filesystem | Network deny + allowlist | Process containment | Notes |
|---|---|---|---|---|
| macOS | Seatbelt SBPL: deny default, allow read of system paths, write only worktree + scratch [F codex/srt] | SBPL denies all network except localhost proxy port; proxy enforces domain allowlist [F srt] | Seatbelt is inherited by children; no PID namespace | `sandbox-exec` deprecated but used by both vendors [F]/[B]. DNS and `trustd` side channels documented by srt [F] |
| Linux | Landlock (and/or bwrap bind mounts: ro root, rw worktree) | bwrap `--unshare-net` + relay over Unix socket to host proxy [F srt/codex]; Landlock TCP rules as a second layer [B] | seccomp denylist (ptrace, io_uring, bpf, mount, unshare, Unix socket creation) | Needs unprivileged userns, blocked by default on Ubuntu 24.04 [F srt]: ship AppArmor profile or fall back to Landlock-only |
| WSL2 | As Linux; also deny `/mnt/c` write | As Linux | As Linux | Detect WSL and apply stricter mounts (codex has `wslg.rs` handling [F]) |
| Windows native | Restricted token + low-IL/AppContainer + ACLs on worktree [F codex/srt] | WFP filters keyed to the sandbox user/SID, proxy on loopback [F codex/srt] | Job object (kill-on-close, UI limits, memory limits) [B] | Needs one-time elevated setup (service) [F]; Schannel-based tools break inside [F srt] |
| Any (strong tier) | VM/container worktree mount | VM network policy | microVM | libkrun / Apple container / Firecracker / youki |

### d4. Verdict (d): BUILD OUR OWN `agent-sandbox` crate as a thin cross-platform orchestrator
No published crate offers macOS+Linux+Windows with network allowlisting. Best strategy: vendor/fork codex-rs's `sandboxing`, `linux-sandbox`, `windows-sandbox-rs`, `network-proxy`, `process-hardening` (Apache-2.0 [F]) rather than rewrite; depend on `landlock`, `seccompiler`, bubblewrap. Size: macOS ~600-1000 lines (SBPL generator + tests); Linux ~1.5-2.5k (bwrap argv builder, landlock, seccomp, net relay); Windows ~4-8k + an elevated helper service (the codex crate is dozens of files [F]); egress proxy ~2-3k (HTTP CONNECT + SOCKS5, per-session allowlist, IP-range filtering, DNS pinning, optional secret-substitution, which codex does [F]). Policy interface: `SandboxSpec { writable: [worktree], readable: [...], net_allow: [host:port], env_allow, limits }` generated by the broker from the Cedar decision, plus conformance tests that try escapes (write outside worktree, connect to 169.254.169.254, DNS exfil, ptrace, Unix socket to ssh-agent / docker.sock, symlink/rename races). Also provide a "microVM tier" adapter (libkrun / Apple container / Firecracker) later.

---------------------------------------------------------------------
## Recommended crate stack

- Vault: `rusqlite` + `chacha20poly1305` (XChaCha) + `hkdf` + `argon2` + `zeroize` + `secrecy` + `region` (mlock) + `hpke` (lease sealing) + `vsss-rs` (optional Shamir) + `keyring` (personal tier) + `aws-sdk-kms` / `azure_security_keyvault_keys` / `cryptoki` (KMS/HSM backends) + `jsonwebtoken` / `octocrab` / `oauth2`. OpenBao via `vaultrs` as an optional backend trait. `age` for exports and backups.
- Policy: `cedar-policy` (+ schema), own approval layer; keep `regorus` as an alternate adapter only if demanded.
- Audit: own hash chain, `ed25519-dalek`, `ct-merkle` for proofs, optional external anchor (witness / S3 object lock / git tag); Tessera as a reference not a dependency.
- Sandbox: `landlock`, `seccompiler`, bubblewrap, macOS `sandbox-exec` with SBPL, `windows-sys`; fork codex-rs pieces; microVM tier later via libkrun / Apple container / Firecracker.
- Process hardening: own crate modelled on codex `process-hardening` (dumpable off, RLIMIT_CORE 0, PT_DENY_ATTACH, env scrub), `libc` memfd/mlock.
- Avoid: `oso` (archived), `birdcage` (archived), `gaol`, `sharks`, `sled`, `merkle-tree`, `orion`/`tink-core` (no advantage).

## Tools to build, ranked by risk (highest first)

1. Lease-issuing vault (`broker-vault`): highest blast radius (all upstream credentials); needs threat modeling, fuzzing, restart/crash recovery tests, external review before release. ~3-5k lines.
2. Cross-platform sandbox + egress proxy (`agent-sandbox`): fails open silently; Windows part is largest and the one with the most unknowns; requires an escape-test suite per OS and kernel/OS version matrix. ~8-15k lines total if vendoring codex-rs, more if from scratch.
3. Policy gate + approval service (`policy-gate`): logic bugs = privilege escalation (terminal access). Cedar gives a verified core; our risk is the entity/context mapping and approval binding. ~2k lines.
4. Audit log (`audit-log` + `audit-verify`): moderate risk, small code; value depends on external anchoring. ~2k lines.
5. SecretBuf + process hardening: low risk, small, but easy to get subtly wrong (copies). ~500 lines.

## Threat model (short)

Compromised broker (assume full RCE on the broker host):
- Can reach: everything in memory while unsealed (KEK/DEKs, GitHub App key unless it lives in KMS/HSM and only `Sign` is callable, decrypted provider sessions, all active leases); can mint leases and approvals; can rewrite the local audit log and policy; can push malicious work to all workers.
- Limits: with KMS/HSM the key cannot be exfiltrated, only abused while the broker has IAM access (use KMS audit logs and narrow IAM conditions); with passphrase unseal, a cold restart needs the operator; externally anchored checkpoints (witness/object-lock) let you detect log rewrite after the fact; per-lease TTLs bound the damage to what was issued and short upstream token lifetimes; refresh tokens held only by the vault mean a leaked lease does not give long-lived access. Provider refresh tokens ARE at risk (long-lived): prefer providers with refresh-token rotation + reuse detection and surface revocation.
- Workers should verify broker-signed decision tokens and pin the broker key, but they cannot detect a fully compromised broker.

Compromised worker (agent or prompt-injected agent on a personal machine):
- Can reach: whatever the sandbox allows: session worktree (write), allowlisted network hosts, leases held for that session (e.g., installation token scoped to the repo), environment and files outside the worktree that are readable (Seatbelt/Landlock policies are read-allow by default in both codex and srt unless denyRead is configured [F srt]: reading `~/.ssh`, browser cookies and keychain files must be explicitly denied).
- Cannot (if sandbox holds): reach other leases, the vault, other users' sessions, prod machines without policy approval. Residual risks: kernel/Seatbelt bypasses, allowlisted-host exfiltration (e.g., `github.com` as exfil channel), DNS exfil if not proxied, token-switching/Windows service paths documented by srt [F], local IPC (ssh-agent, docker.sock, XPC, Unix sockets), a malicious worker lying in audit events (so the broker must log what it observes: lease issue, proxy connections, terminal bytes, not only worker self-reports).
- Mitigation: short leases bound to worker identity and session id (HPKE to worker key), egress proxy logs, per-session scoped tokens (repo-level, read-only by default), revocation on session end, never place long-lived secrets in the worker; use secret substitution in the proxy so the agent only sees placeholders (codex network-proxy does this [F]).

Remote terminal / peer calls: the policy engine runs only on the broker; a worker cannot self-authorize; labels (`prod-db`, `vpn:corp`) are broker-held attributes of the machine registration, not worker-reported claims; approvals bind to a session + command hash + expiry.

## Open questions / unverified [B]
- Whether codex-rs crates are consumable as published crates (appear in-tree only); licence and stability of vendoring.
- Audit status for `age`, `vsss-rs`, `hpke`, `cedar-policy` (not checked); `keyring` 4.x breaking changes vs 3.6; `regorus` licence (API reported NOASSERTION).
- Current macOS behavior of `sandbox-exec` on macOS 26; Landlock ABI coverage on the lowest supported kernel.
- Web search was not run; no CVE/advisory (RustSec) check was done. Run `cargo audit`/RustSec lookups for each chosen crate before committing.
