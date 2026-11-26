# Rust backbone for the worker daemon: crate and tool research

Research date: 2026-11-26 (all "latest" values are as of that day; rmcp moved from 3.11.0 to 3.12.0 while this was being written).
Method: crates.io API, GitHub API (stars, issues, push dates), official vendor docs fetched with WebFetch, plus a few web-search snippets.

Tags: **[F]** fetched from the primary source this session; **[S]** web-search snippet only (secondary/third party); **[B]** background knowledge, not verified this session.
Stars/issues are GitHub counts on 2026-11-26. "dl" = crates.io total downloads.
No legal opinions: where a vendor doc states a policy sentence it is quoted as a documentation fact only.

---------------------------------------------------------------------------------------------------

## 0. Headline findings (read this first)

1. **ACP is real, stable at protocol v1, and has an official Rust SDK, but it is an editor-to-agent protocol.** It does not solve credentials, limits, worktrees, remote terminals or peer tools. Use it as one of three "driver" back-ends, not as the whole design. [F]
2. **There is no official Rust SDK for Claude Code.** The official SDKs are TypeScript and Python; Anthropic's own docs say to run the CLI as a subprocess for other languages. A crates.io crate named `claude-agent-sdk` exists but its repository URL (`anthropics/claude-agent-sdk-rust`) returns 404 on GitHub, so treat it as unverified/unofficial. [F]
3. **Codex is the easiest agent to drive from Rust and the best-documented for lease injection.** `codex app-server` (JSON-RPC over stdio) has an experimental login mode `chatgptAuthTokens` in which the host supplies the access token and answers refresh requests, and `cli_auth_credentials_store = "ephemeral"` keeps credentials in process memory only. That is almost exactly the "lease held in memory, revoked after" shape. [F]
4. **Claude Code has no documented "host supplies the subscription token and answers refresh" mode.** Documented injection points are env vars (`ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY`, `CLAUDE_CODE_OAUTH_TOKEN`), `apiKeyHelper`, a per-session `CLAUDE_CONFIG_DIR`, and a gateway via `ANTHROPIC_BASE_URL`. `CLAUDE_CODE_OAUTH_TOKEN` (from `claude setup-token`) is a one-year, inference-only token. [F]
5. **A loopback credential-injecting proxy is supported by all three agents' documented config** (Claude `ANTHROPIC_BASE_URL`; Codex `model_providers.*.base_url` / `openai_base_url`; OpenCode provider `baseURL`) and gives a stronger property than env injection: the agent process never holds the real credential. Codex even ships one (`codex-responses-api-proxy`, reads the key from stdin) in its repo, though it is not published to crates.io. [F]
6. **Codex's Rust crates are open source (Apache-2.0) but not published**: the workspace version is `0.0.0`; the only `codex-*` crates on crates.io (e.g. `codex-protocol 0.63.0`) come from a third-party fork (`namastexlabs/codex`). Reuse means a pinned git dependency or vendoring, against a repo that ships a release every few days (rust-v0.172.0 on 2026-11-24). [F]
7. **Biggest real gaps (build our own):** (a) lease/credential injection layer incl. loopback proxy, (b) cross-OS per-session resource limits + sandbox (macOS has no cgroups; Claude Code's own sandbox does not exist on native Windows), (c) a unified agent-event normaliser, (d) peer-tools MCP server, (e) a thin worktree manager. PTY, process-tree kill, MCP and ACP can mostly be taken off the shelf.
8. **Two machines on one account is the riskiest unknown.** Codex docs explicitly say not to share one `auth.json` across concurrent jobs or machines (refresh rotation). Claude docs say nothing on concurrent same-login use; they do say a stored login has end dates that "using Claude Code doesn't extend". The lease spike must test this empirically. [F]

---------------------------------------------------------------------------------------------------

## 1. ACP (Agent Client Protocol, Zed)

### 1.1 Status of the spec and the crates

| Item | Value | Tag |
|---|---|---|
| Spec repo | `agentclientprotocol/agent-client-protocol`, 4,747 stars, 30 open issues, Apache-2.0, pushed 2026-11-26 | [F] |
| Stable protocol version | "The current stable ACP protocol version is `1`." v2 schema exists in `schema/v2` and is "Preview", not frozen | [F] |
| Schema crate `agent-client-protocol-schema` | 1.22.0 on crates.io (2026-11-23); GitHub release `schema-v1.35.0` (2026-11-23). Crate and schema-release numbers are separate from wire version | [F] |
| Rust SDK `agent-client-protocol` | **5.6.1, released 2026-11-25**, 6.7M dl, repo `agentclientprotocol/rust-sdk`, 248 stars, 7 open issues, Apache-2.0 | [F] |
| SDK workspace crates | `-http` (HTTP/SSE + WebSocket transports, 5.6.1), `-rmcp` (rmcp integration), `-derive`, `-conductor` (proxy chains), `-polyfill`, `-cookbook`, `-test`, `-trace-viewer` | [F] |
| Older/other crates | `agent-client-protocol-tokio 0.11.1` (2026-04-21), `sacp 11.0.0` (2026-03-16, Symposium's extensions) | [F] |
| MCP over ACP | Native "MCP-over-ACP" is opt-in via the `unstable_mcp_over_acp` feature; stable v1 supports per-session and global proxy attachment | [F] |
| Maturity flag | Major version 5 after about a year means the Rust API has had several breaking releases; pin exact versions | [F, inference] |

### 1.2 Who supports ACP

From the official agents page (agentclientprotocol.com/overview/agents) [F]: Claude Agent (via adapter), Codex CLI (via adapter), OpenCode, Gemini CLI, GitHub Copilot, Cursor, Goose, Cline, Junie, Kiro CLI, Qwen Code, Kimi CLI, Mistral Vibe, OpenHands, Factory Droid, Augment Code, Pi (via adapter), and about 40 more. The page marks adapters only with "via"; OpenCode and Gemini CLI have no "via" note, so native support is inferred, not stated.

Adapters [F unless noted]:
- **Claude Code**: `agentclientprotocol/claude-agent-acp` (npm `@agentclientprotocol/claude-agent-acp`), 2,821 stars, 150 open issues, pushed 2026-11-26. It is built on the Claude Agent SDK. Releases attach standalone executables (Linux glibc/musl, macOS, Windows; x64/arm64) containing the adapter plus the `claude` CLI, no Node needed; `CLAUDE_CODE_EXECUTABLE` points it at an existing CLI. Supports permission requests, terminals, client MCP servers including MCP-over-ACP, ACP v1 and v2 (negotiated; `CLAUDE_AGENT_ACP_PROTOCOL` pins). The old `zed-industries/claude-code-acp` name resolves to the same repo.
- **Codex**: `agentclientprotocol/codex-acp` (npm `@agentclientprotocol/codex-acp`); the earlier `zed-industries/codex-acp` is **archived** (last push 2026-07-22). It spawns the Codex App Server and translates; auth = ChatGPT login (`NO_BROWSER=1` hides it), `CODEX_API_KEY`/`OPENAI_API_KEY`, or client-provided custom gateway. Bundles a compatible `@openai/codex`; `CODEX_PATH` overrides.
- **OpenCode**: `opencode acp` subcommand [B]. Not verified this session.

### 1.3 Table: ACP

| Need | Best option | Version / last release | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| Talk to many agents with one protocol (daemon acts as ACP **client**) | `agent-client-protocol` (+ `-http`, `-rmcp`) | 5.6.1 / 2026-11-25 | Official, active, 248 stars, 7 issues, high churn (v5) | No credential or lease concept; no resource limits; adapters are Node/Bun-bundled processes (extra binaries to ship per OS); Claude adapter wraps the Agent SDK so Claude-specific controls (hooks, `--permission-prompt-tool`) are only what the adapter exposes; v2 still preview | **USE WITH A THIN WRAPPER**: wrap in our `AgentDriver` trait; spawn adapters ourselves so we control env, cwd, process group and limits |

---------------------------------------------------------------------------------------------------

## 2. MCP in Rust and exposing peer tools

| Item | Value | Tag |
|---|---|---|
| `rmcp` (official) | **3.11.0 (2026-11-17); 3.12.0 appeared 2026-11-26**; 55.4M dl; repo `modelcontextprotocol/rust-sdk`, 4,146 stars, 74 open issues, pushed 2026-11-25. GitHub reports license as NOASSERTION; crates badge shows a license, check `Cargo.toml` before adoption | [F] |
| Spec support | Implements stable MCP `2026-07-28`, backward compatible with `2025-11-25`: tools, resources, prompts, sampling, elicitation, roots, tasks (long-running tools), stateless streamable HTTP, OAuth support, `rmcp-macros` for tool definitions. 3.x had breaking changes (migration guide) | [F] |
| `rust-mcp-sdk` (alt) | 2.0.0 (2026-08-27), 356k dl, community (`rust-mcp-stack`) | [F] |
| ACP bridge | `agent-client-protocol-rmcp` connects rmcp servers to ACP sessions | [F] |
| How agents consume MCP | Claude: `--mcp-config <file-or-json>`, url and stdio entries, validated at startup, failures visible in `system/init` `mcp_server_errors`. Codex: `mcp_servers` in config.toml, or ACP client-provided servers. ACP: per-session MCP servers in `session/new`, plus MCP-over-ACP | [F] |

### Table: MCP / peer tools

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| MCP server + client in Rust | `rmcp` | 3.12.0 / 2026-11-26 | Official, very high downloads, spec-current, 74 open issues, recent major (3.x) | Nothing core; semantics of "peer tools" are ours | **USE** |
| Expose peer tools (tools that call other agents/machines/communicator through the broker) | rmcp server inside the daemon, per-session | n/a | n/a | No product-level peer-tool layer exists anywhere | **BUILD OUR OWN** (see section 12, tool T6) |

Design notes (our recommendation): one loopback streamable-HTTP MCP endpoint per daemon, with a **per-session bearer token in the URL/headers** passed in the session's MCP config; identity of the calling session is derived from the token, not from tool arguments. Alternative for Claude/Codex without HTTP: a `daemon mcp-shim` stdio entry. For ACP agents, MCP-over-ACP avoids opening a port at all (unstable feature).

---------------------------------------------------------------------------------------------------

## 3. Driving Claude Code from Rust

### 3.1 Facts [F, from code.claude.com docs fetched 2026-11-26]

- **SDKs**: TypeScript (`@anthropic-ai/claude-agent-sdk`, GitHub 1,904 stars, release v0.3.332 on 2026-11-25) and Python (`claude-agent-sdk`, 8,645 stars, release v0.2.189 on 2026-11-25). Docs: "To drive the same agent loop from a language other than Python or TypeScript, run the CLI as a subprocess with the `-p` flag and `--output-format json`." There is **no official Rust SDK**. The SDK "runs the Claude Code binary".
- **Non-interactive CLI**: `claude -p`; `--output-format text|json|stream-json`; `--verbose --include-partial-messages` for token deltas; `--json-schema` for structured output; `--input-format stream-json` (named in docs for prompts); `--bare` (skips hooks/skills/MCP/CLAUDE.md discovery; recommended for scripted calls, "will become the default for -p"; **does not read OAuth or keychain**, needs `ANTHROPIC_API_KEY` or `apiKeyHelper`); `--max-turns` / `CLAUDE_CODE_MAX_TURNS`; `--max-budget-usd`; `--append-system-prompt`; `--settings <file-or-json>`; `--mcp-config`; `--agents`; `--plugin-dir`.
- **Stream events**: first event is `system/init` (model, tools, `mcp_servers`, `plugins`, `capabilities` array such as `interrupt_receipt_v1` for feature detection); `system/api_retry` (fields attempt, retry_delay_ms, error_status, error category); `stream_event` deltas; `assistant`/`user` messages with `parent_tool_use_id` for subagents (`--forward-subagent-text`); `result` message (cost, `permission_denials`); `permission_denied` system messages; `session_state_changed` with `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS=1`. Docs warn a message can follow a `result` and start another turn, so find results by `type`.
- **Permissions in headless**: since v2.1.302 `-p` starts in Manual mode; a call that needs approval is denied unless approved by an allow rule, a `PermissionRequest` hook, or `--permission-prompt-tool` (an MCP tool). Modes: `default`, `acceptEdits`, `plan`, `auto` (classifier), `dontAsk`, `bypassPermissions`. `--permission-prompts none` (v2.1.259+) or `permissions.denyInsteadOfPrompting` makes unattended runs deny instead of waiting. Evaluation order: hooks, deny rules, ask rules, mode, allow rules, `canUseTool`. `bypassPermissions` refuses to start as root outside a recognised sandbox.
- **Hooks**: events include `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `Stop`, `PreToolUse`, `PermissionRequest`, `PostToolUse`, `SubagentStart/Stop`, `Notification`, `Elicitation`; handler types `command`, `http`, `mcp_tool`, `prompt`, `agent`. **HTTP hooks POST the event JSON to a URL** (example uses `http://localhost:8080/...` with bearer token from an allow-listed env var). Stdin fields: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `tool_name`, `tool_input`, `tool_use_id`. Exit code 2 = blocking error. Admins can restrict with `allowedHttpHookUrls`.
- **Session resume**: `--continue` (most recent), `--resume <session_id>`, or `--resume <absolute path to .jsonl transcript>`; session found by ID in any project on the machine; `--output-format json` returns `session_id`. Transcripts are local files. Resumed runs report whole-conversation cost.
- **Stopping**: SIGTERM exits 143, leaves the in-flight turn unfinished with no result, kills the Bash process tree it started, runs `SessionEnd` hooks. SIGINT or SDK `interrupt()` ends the turn properly. `CLAUDE_CODE_RESUME_INTERRUPTED_TURN=1` continues an interrupted turn on resume. Piped stdin is capped at 10MB. After the turn, a `-p` run can stay open up to 10 minutes waiting on background work (`CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS`).
- **Vendor documentation sentence (quoted, not interpreted)**: "Unless previously approved, Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK. Use the API key authentication methods described in the Quickstart instead." (Agent SDK overview page). The same page lists branding rules ("Claude Code" or "Claude Code Agent" not permitted as names for a third-party product).
- **Control protocol** (the SDKs speak `--input-format stream-json --output-format stream-json` with `control_request` / `control_response` messages for `can_use_tool`, `interrupt`, `set_permission_mode`, MCP): [B]; the docs page for it was not fetched, but the TS reference mentions `canUseTool`, `interrupt()`, `setPermissionMode()` [F].

### 3.2 Rust crates that wrap the CLI (all third party)

| Crate | Version / date | Notes | Tag |
|---|---|---|---|
| `claude-codes` | 2.1.333 / 2026-11-25; repo `meawoppl/rust-code-agent-sdks`, 29 stars, 5 issues, pushed 2026-11-25 | Typed serde models of the stream-json protocol. Version = "tested against" Claude CLI 2.1.332, nightly drift checks. Sibling crates `codex-codes` (0.169.14), `opencode-codes`, `pi-codes`, etc. Single maintainer; small community | [F] |
| `claude-wrapper` | 0.14.11 / 2026-11-09, 8.2k dl | Type-safe CLI wrapper | [F] listing |
| `claude-code-agent` | 0.8.0 / 2026-11-20, 58 dl | "persistent subprocess, hook callbacks" | [F] listing |
| `claude-agent-sdk` | 0.1.1 / 2025-09-30, 4.4k dl | Repo link `anthropics/claude-agent-sdk-rust` is 404 on GitHub. Stale and not verifiably official | [F] |
| `claude-agent-sdk-rust` | 1.0.0 / 2026-03-03 | Repo `Wally869/...` not found via API | [F] |
| `cc-sdk` 0.8.1, `claude-code-rs` 0.1.1, `claude-cli-sdk` 0.5.1, `claude-sdk-rust` 0.1.1 etc. | various, tiny download counts | Hobby scale | [F] listing |

### Table: Claude Code driver

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| Spawn `claude -p --input-format stream-json --output-format stream-json`, parse events, answer permission control requests, interrupt, resume | `claude-codes` for types; our own process/IO loop | 2.1.333 / 2026-11-25 | Single-maintainer but version-tracked with live tests | Stream protocol is not a stable public contract (docs list `capabilities` for feature detection, nothing versioned); no lease concept; no limits | **USE WITH A THIN WRAPPER**: depend on `claude-codes` (or vendor its types) behind our `AgentDriver`; own spawn/supervision; add a golden-file contract test per Claude release |
| Claude via ACP instead | `claude-agent-acp` standalone binary | see section 1 | Active | Bundles Agent SDK + CLI (~large), second layer of translation | Optional second path; keep native stream-json path as the reference |

---------------------------------------------------------------------------------------------------

## 4. Driving Codex from Rust

### 4.1 Facts [F unless noted]

- **Repo**: `openai/codex`, 136,532 stars, 28,719 open issues, Apache-2.0, pushed 2026-11-26, latest release `rust-v0.172.0` (2026-11-24). The Rust workspace is `codex-rs`.
- **`codex exec`** (docs now at learn.chatgpt.com/docs/non-interactive-mode): `--json` JSONL events (`thread.started`, `turn.started`, `turn.completed`, `turn.failed`, `item.*`, `error`); `--output-schema`; `-o`; `--ephemeral` (no rollout files); `--sandbox read-only|workspace-write|danger-full-access` (default read-only); `--ignore-user-config`; `--skip-git-repo-check`; `resume --last|<SESSION_ID>`; stdin as prompt; `CODEX_API_KEY` for a single invocation. Exit codes not documented.
- **App-server** (docs: learn.chatgpt.com/docs/app-server): JSON-RPC 2.0 (header omitted), transports `stdio://` (JSONL, default), `ws://` (labelled "experimental and unsupported"; non-loopback allows unauthenticated by default during rollout; `--ws-auth capability-token|signed-bearer-token`), `unix://`, `off`. Methods: `initialize` then `initialized`, `thread/start`, `thread/resume`, `thread/fork`, `turn/start`, `turn/steer`, `turn/interrupt`; notifications `turn/*`, `item/*`, `item/agentMessage/delta`, `thread/status/changed`; server requests for approvals (`item/permissions/requestApproval`, `mcpServer/elicitation/request`, `tool/requestUserInput`). Schema generation: `codex app-server generate-ts --out` and `generate-json-schema --out`; output matches the generating version. `capabilities.experimentalApi=true` unlocks gated methods (e.g. `process/spawn`).
- **Auth over app-server**: `account/read` (optional `refreshToken`), `account/login/start` with types `apiKey`, `chatgpt`, `chatgptDeviceCode`, and experimental `chatgptAuthTokens`, `amazonBedrock`; `account/logout`; notifications `account/updated`, `account/login/completed`, `account/rateLimits/updated`. In `chatgptAuthTokens` mode the host passes `accessToken`, `chatgptAccountId`, optional `chatgptPlanType`, "must refresh the token when asked"; on a 401 the server sends `account/chatgptAuthTokens/refresh` (with `reason`, `previousAccountId`) and retries after the host replies, timeout about 10 s.
- **codex-rs crates** (directory listing, [F]): `app-server`, `app-server-protocol`, `app-server-client` (in-process client used by exec and tui), `app-server-remote-client`, `app-server-daemon`, `app-server-transport`, `exec`, `exec-server`, `core`, `protocol`, `login`, `keyring-store`, `secrets`, `sandboxing`, `linux-sandbox` (bubblewrap + seccomp, legacy Landlock path), `windows-sandbox-rs`, `windows-sandbox-service`, `bwrap`, `network-proxy` (HTTP + SOCKS5 policy proxy, optional MITM, CA key in memory), `responses-api-proxy`, `rmcp-client`, `execpolicy`, `hooks`, `worktree`, `git-utils`, `workload-identity`, `thread-store`, `message-board*`. Workspace: `version = "0.0.0"`, edition 2024, Apache-2.0.
- **Publishing status**: `codex-linux-sandbox`, `codex-windows-sandbox`, `codex-network-proxy`, `codex-app-server-client`, `codex-sandboxing`, `codex-keyring-store`, `codex-responses-api-proxy` are **not on crates.io**. `codex-protocol 0.63.0` / `codex-app-server-protocol 0.63.0` (2025-12-11) on crates.io are from the fork `namastexlabs/codex`, not OpenAI. Third-party typed SDK: `codex-codes 0.169.14` (2026-11-25, same author as `claude-codes`).
- **`codex-responses-api-proxy`** README [F]: strict proxy that forwards only `POST /v1/responses` to api.openai.com, others get 403; reads the API key from **stdin** so an unprivileged user cannot read it; `--port`, `--server-info`, optional `--http-shutdown`; also GitHub Actions OIDC exchange. Codex is pointed at it with `model_providers.<id>={ base_url='http://127.0.0.1:PORT/v1', wire_api='responses' }` via `-c`.
- **Provider config** [S]: `model_providers.<id>` keys `base_url`, `env_key`, `wire_api`, `http_headers`, `env_http_headers`, `query_params`, `requires_openai_auth`; command-backed token provider `[model_providers.<id>.auth]` with `command`, `args`, `timeout_ms`, `refresh_interval_ms`; `openai_base_url` for the built-in provider; project-level `.codex/config.toml` is **ignored** for `model_providers`, `openai_base_url`, `model_provider` (set them in user config or via `-c` on the command line). Not confirmed on the official config-reference page in this session (fetch 404'd) - verify.

### Table: Codex driver

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| Drive Codex sessions with streaming, approvals, interrupt, resume | Spawn `codex app-server` (stdio) and speak JSON-RPC; generate Rust types from `generate-json-schema` (or use `codex-codes`) | codex CLI rust-v0.172.0 / 2026-11-24; `codex-codes` 0.169.14 | Official protocol, very active, but rapidly changing; WS transport unsupported; some methods experimental | Types must be regenerated per Codex version; protocol drift risk | **USE WITH A THIN WRAPPER** |
| Reuse codex-rs crates (sandbox, network-proxy, responses-api-proxy, keyring-store, worktree) | Pinned git dependency on `openai/codex` or vendored subset | workspace `0.0.0`, tags like `rust-v0.172.0` | Apache-2.0, high quality, but internal APIs, not semver, huge dependency graph | Not published; no API stability promise; build time; Windows sandbox crates are tied to Codex's own config model | **USE WITH A THIN WRAPPER only for narrow, leaf crates** (`windows-sandbox-rs`, `linux-sandbox` as reference or binaries); prefer **spawning the `codex` binary's own `codex sandbox` subcommand** [S: README shows `codex sandbox ... -- cmd`] over linking crates |
| Codex via ACP | `codex-acp` | see section 1 | Active, official org | One more hop | Optional |

---------------------------------------------------------------------------------------------------

## 5. OpenCode and other harness servers

| Item | Value | Tag |
|---|---|---|
| OpenCode repo | now `anomalyco/opencode` (old `sst/opencode` redirects), 229,323 stars, 4,192 open issues, MIT, pushed 2026-11-26 | [F] |
| Server API | HTTP server; docs page describes an "experimental HttpApi surface", OpenAPI 3.1.0 at `/docs/openapi.json`, 190 operations. Sessions: `POST /api/session`, `POST /api/session/{id}/prompt` (returns once **queued**, not when finished), `/interrupt`, `/fork`, `/permission`, `/diff`, `/shell`; wait via `/api/experimental/session/{id}/wait` or `session.execution.*` events; log endpoint with `follow=true`. Auth by pairing: `POST /api/pair` gives a single-use code, redeemed at `/auth/connect/{code}` for a session token. Credential routes `GET/POST /api/credential`, integration connect routes for `key`, `external`, `oauth`, `command` | [F] |
| CLI | `opencode run` (headless), `opencode --standalone` (private server instead of shared background service), `opencode --server <url>`, `opencode debug paths` (db, data, config, state ...), env `OPENCODE_DB` | [F] |
| Provider config | custom provider `env` list ("Ordered environment variable names that can provide the credential"), `settings.baseURL` override per provider (example: proxy for `anthropic`), `{env:VAR}` substitution; `AWS_BEARER_TOKEN_BEDROCK` etc. Credential storage path not given on pages fetched | [F] |
| ACP | OpenCode listed on ACP agents page without "via" | [F] |
| Rust client | `opencode-codes` (meawoppl) [F listing]; or generate from OpenAPI (e.g. progenitor) [B] | |
| Other harnesses with a Rust SDK | `github-copilot-sdk 1.0.35` (2026-11-19, "programmatic control of the GitHub Copilot CLI via JSON-RPC") [F listing]; `oneharness 0.32.5` (CLI unifying many harnesses, 1 star, 37 open issues) [F] - too small to depend on; `embacle 0.48.0` [F listing] | |
| Gemini CLI, Goose, Cline, Cursor etc. | Reach via ACP | [F] |

### Table: OpenCode and others

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| OpenCode sessions | Run `opencode serve`/`--standalone` per worker session bound to loopback, talk HTTP+SSE with a client generated from its OpenAPI; or `opencode acp` | n/a (CLI version from install) | Huge project, but the HTTP surface is labelled experimental; large churn | Rust client is third-party; per-session isolation depends on `--standalone`; credential path/env behaviour needs a spike | **USE WITH A THIN WRAPPER** (prefer ACP first; HTTP second) |
| "Other" agents | ACP client | see section 1 | | Per-agent auth quirks | **USE** ACP, no per-agent code unless needed |

---------------------------------------------------------------------------------------------------

## 6. PTY, ConPTY, terminal emulation, web terminal

| Crate / tool | Version / last release | Stars / issues / notes | Tag |
|---|---|---|---|
| `portable-pty` | **0.9.0 / 2025-02-11** (9 months old at crates.io, but monorepo `wezterm/wezterm` active: 29,707 stars, 1,984 open issues, pty/ commits Aug-Sep 2026 e.g. winapi to windows-sys) | 32.2M dl, MIT. Unix openpty + Windows ConPTY behind one trait; blocking readers/writers (wrap with `spawn_blocking`/threads for tokio) | [F] versions, [B] API |
| `pty-process` | 0.5.4 / 2026-10-19 | 6.0M dl, Unix only; has async (tokio) support [B]. Hosted at git.tozt.net | [F] version, [B] features |
| `winpty-rs` | 1.0.8 / 2026-10-28 | 1.07M dl; ConPTY and winpty wrapper | [F] listing |
| `conpty` | 0.7.0 / 2024-09-23 | stale | [F] listing |
| `alacritty_terminal` | 0.26.0 / 2026-04-06 | 3.1M dl; alacritty repo 66,308 stars; library for terminal emulator state, API unstable (pre-1.0) | [F] |
| `vt100` | 0.18.1 / 2026-10-19 | 22.2M dl, `doy/vt100-rust` 127 stars, 15 issues; screen state parser, can render current screen as escape sequences for a reconnecting client [B] | [F] |
| `wezterm-term` | **not on crates.io** | git dependency on wezterm only | [F] |
| `xterm.js` | repo `xtermjs/xterm.js`, 21,388 stars, 346 open issues, pushed 2026-11-25; npm packages `@xterm/xterm`, `@xterm/addon-fit`, `@xterm/addon-attach` [B] | web side | [F] stars, [B] packages |

How to stream and resize [B, standard practice]: PTY master bytes go to the browser as binary WebSocket frames, input comes back as binary frames; resize is a separate JSON control message (cols, rows) that calls `MasterPty::resize` (ioctl `TIOCSWINSZ` on Unix, `ResizePseudoConsole` on Windows); xterm.js `fit` addon computes size client side; keep a bounded ring buffer (and optionally a `vt100` screen) per session for reconnect/replay; apply backpressure (pause reading PTY when the WebSocket buffer is full) and flow control; Windows ConPTY re-emits screen state on attach and emits VT sequences, so it needs ConPTY from Windows 10 1809+. For agent sessions the PTY is a **second channel**: the agent itself is driven through structured protocols, while the remote terminal is a separate shell PTY in the same worktree (or a PTY for an agent's interactive TUI mode if wanted).

### Table: PTY

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| Cross-OS PTY spawn/resize | `portable-pty` | 0.9.0 / 2025-02-11 | Widely used (wezterm), release cadence slow but repo active | No async API; no process-group/job-object integration; ConPTY edge cases (handle inheritance) | **USE WITH A THIN WRAPPER** (tokio bridge + kill-tree via section 7) |
| Server-side screen model for reconnect/snapshot | `vt100` | 0.18.1 / 2026-10-19 | Small but stable, heavy downloads | Not a full emulator (limited modes); fine for snapshot | **USE** (alternative `alacritty_terminal` if fidelity matters; API churns) |
| Web terminal | `xterm.js` + addons | active | Industry standard | n/a | **USE** |
| Terminal WebSocket service (framing, resize, replay, auth, backpressure) | none ready-made | n/a | n/a | Product-specific | **BUILD OUR OWN** (T7) |

---------------------------------------------------------------------------------------------------

## 7. Process supervision, limits, sandboxing

| Crate | Version / last release | Notes | Tag |
|---|---|---|---|
| `tokio::process` | part of tokio | `kill_on_drop`; no process-group/job-object support itself; `Command::process_group` (Unix) exists in std [B] | [B] |
| `process-wrap` | **11.0.0 / 2026-11-24**, 29.8M dl, `watchexec/process-wrap` 53 stars, 1 issue, Apache-2.0 or MIT, MSRV 1.88 | Composable wrappers: `ProcessGroup`, `ProcessSession`, `JobObject`, `KillOnDrop`, std and tokio frontends. Successor to `command-group` (5.0.1, last release 2023-11-18, stale) | [F] |
| `tokio-process-tools` | 0.11.3 / 2026-10-06, 65k dl | Output handling for tokio children | [F] |
| `processkit` | 3.3.4 / 2026-08-22, 67k dl | "whole-tree kill-on-drop" for tokio; small | [F] listing |
| `win32job` | 2.1.0 / 2026-11-10, 1.87M dl, 25 stars | Safe Windows Job Object wrapper (memory/active-process limits, kill-on-close) [B for exact limits exposed] | [F] |
| `windows-spawn` | 0.1.0 / 2026-08-03 | "explicit handle, Job, mitigation, ConPTY" creation; brand new | [F] listing |
| `nix` | **0.32.0 / 2026-11-17**, 1.03B dl | `setrlimit`, `killpg`, signals, `setsid`, prctl via libc; Unix only | [F] |
| `cgroups-rs` | 0.5.1 / 2026-07-14, 8.1M dl, kata-containers, 156 stars | cgroup v1/v2 API; needs write access to a delegated cgroup subtree (systemd user slices) [B] | [F] |
| `landlock` | 0.4.8 / 2026-11-20, 22.7M dl | Linux filesystem sandboxing | [F] |
| `sysinfo` | 0.40.4 / 2026-11-16, 257M dl, GuillaumeGomez | Cross-OS process CPU/memory polling; needed for macOS limit enforcement-by-polling | [F] |

Facts that decide design [B unless marked]:
- **Unix**: put each session in its own process group/session; kill with `killpg`; SIGTERM, wait, SIGKILL. Claude Code kills its own Bash tree on SIGTERM [F], but grandchildren that daemonise escape, so a group/session kill by the supervisor is still needed.
- **Windows**: Job Object with `KILL_ON_JOB_CLOSE`, plus `ActiveProcessLimit`, per-process and job memory limits, and CPU rate control (`JobObjectCpuRateControlInformation`); child processes inherit the job.
- **Linux**: cgroup v2 (memory.max, cpu.max, pids.max) when delegated; fallback rlimits (RLIMIT_AS, NOFILE, NPROC, CPU).
- **macOS**: no cgroups; `RLIMIT_AS` is weak/unreliable; practical enforcement is polling `proc_pid_rusage` (via `sysinfo`) and killing the group, plus `RLIMIT_NOFILE`/`CPU`. **This is a real gap with no crate.**
- **Agent-native sandboxes**: Claude Code sandboxed Bash: Seatbelt on macOS, bubblewrap on Linux/WSL2, **native Windows not supported** (runs unsandboxed), covers only shell commands (Read/Edit/Write/MCP/hooks run outside), `sandbox.failIfUnavailable`, built on `@anthropic-ai/sandbox-runtime` (7,282 stars, "Beta Research Preview") [F]. Codex: `--sandbox` modes, `linux-sandbox` (bwrap+seccomp), `windows-sandbox-rs`, `codex sandbox` subcommand [F/S].

### Table: supervision and limits

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| Spawn, group, kill tree on Unix and Windows | `process-wrap` (tokio) | 11.0.0 / 2026-11-24 | Active, 53 stars, parity tests from command-group | No limits, no PTY integration | **USE** |
| Unix signals/rlimits/pgroups | `nix` | 0.32.0 / 2026-11-17 | Standard | n/a | **USE** |
| Windows job limits | `win32job` (+ `windows-sys` for CPU rate) | 2.1.0 / 2026-11-10 | Small, maintained | CPU rate control likely not exposed (verify) | **USE WITH A THIN WRAPPER** |
| Linux cgroup limits | `cgroups-rs` or shell out to `systemd-run --user --scope -p MemoryMax=` | 0.5.1 / 2026-07-14 | OK | Delegation and distro variance | **USE WITH A THIN WRAPPER** |
| Resource monitoring | `sysinfo` | 0.40.4 | Standard | Cost per refresh; per-process I/O limited by OS | **USE** |
| Unified per-session limits (memory, CPU, pids, wall-clock, disk, network egress) across macOS, Windows, Linux | none | n/a | n/a | macOS enforcement, Windows sandbox for Claude, disk quota in worktree | **BUILD OUR OWN** (T3) |

---------------------------------------------------------------------------------------------------

## 8. Git worktree management

| Option | Version / date | Facts | Tag |
|---|---|---|---|
| `gix` | **0.91.0 / 2026-11-22**, `GitoxideLabs/gitoxide` 12,175 stars, 28 open issues, 59M dl | Crate-status: "open a repository with worktrees" done, "create linked worktrees" done, status/diff/fetch/clone done; **not done**: `checkout`/`switch`/`restore`/`reset` orchestration, `merge`, `rebase`, `cherry-pick`, `stash`, `push`, client hooks | [F] |
| `git2` (libgit2) | **0.21.0 / 2026-10-06**, `rust-lang/git2-rs` 2,125 stars, 183 open issues, 130M dl | libgit2 has worktree add/list/prune APIs [B]; C dependency (OpenSSL/libssh2 on non-macOS builds, build pain on Windows) [B]; no hooks execution | [F] versions, [B] rest |
| Shell out to `git` | n/a | `git worktree add -b <branch> <path> <base>`, `worktree list --porcelain`, `worktree remove --force`, `worktree prune`, `worktree lock`; runs hooks and respects the user's config, credential helpers, `.gitattributes`, sparse checkout, submodules; needs git installed (Git for Windows required on Windows) | [B] |
| codex-rs `worktree`, `git-utils` crates | unpublished | internal | [F] listing |

Recommendation: **shell out to `git`** for all mutating operations (the agent will also use the git CLI, so behaviour must match), with a per-repo async mutex around `worktree add/remove/prune` (they take locks in `.git/worktrees` and the config; concurrent calls can fail) [B]; use `gix` read-only for fast status/diff summaries and to read refs without spawning processes if profiling justifies it. Keep worktrees under a daemon-managed root, record owner/lease in a sidecar file, use `git worktree lock` while a session is alive, and reconcile (prune orphans) at daemon start.

| Need | Best option | Verdict |
|---|---|---|
| Create/remove/list worktrees, branch naming, cleanup after crash | `git` CLI | **USE WITH A THIN WRAPPER** - build a small `WorktreeManager` (about 500-900 lines: porcelain parsing, locking, orphan reconciliation, disk-usage and quota hooks, Windows long-path handling) |
| Fast read-only repo introspection | `gix` 0.91.0 | **USE** (optional) |
| `git2` | 0.21.0 | Not recommended: C dependency, 183 open issues, no gain over CLI |

---------------------------------------------------------------------------------------------------

## 9. Credentials: how each agent stores, refreshes and accepts them

### 9.1 Claude Code [F unless noted; source: code.claude.com/docs/en/authentication, env-vars, llm-gateway, headless]

**Storage**
| OS | Location |
|---|---|
| macOS | Encrypted macOS Keychain; if Keychain rejects the write (e.g. locked in SSH) falls back to `~/.claude/.credentials.json`, mode 0600 |
| Linux | `~/.claude/.credentials.json`, mode 0600 |
| Windows | `%USERPROFILE%\.claude\.credentials.json` (inherits profile directory ACLs). No Credential Manager use is documented on the page |
| Any, with `CLAUDE_CONFIG_DIR` | `.credentials.json` under that directory, **and the macOS Keychain entry is keyed to that directory**, so a different config dir reads a different entry |
| Third-party evidence [S] | Keychain generic-password service `Claude Code-credentials`, JSON with `claudeAiOauth` containing access and refresh tokens; access token lifetime about 8 h; refresh via `platform.claude.com/v1/oauth/token`. Unofficial; verify in the spike |

**Authentication precedence** (official order): (1) cloud provider env (`CLAUDE_CODE_USE_BEDROCK|VERTEX|FOUNDRY`); (2) `ANTHROPIC_AUTH_TOKEN` (Bearer); (3) `ANTHROPIC_API_KEY` (`X-Api-Key`; in `-p` always used if present; interactive asks once); (4) `apiKeyHelper` script output; (5) `CLAUDE_CODE_OAUTH_TOKEN` (long-lived, from `claude setup-token`); (6) Anthropic profile / federation credentials; (7) subscription OAuth from `/login`. A signed-in Claude apps gateway session outranks all.

**Every documented credential-related variable or flag (found in fetched pages)**
- `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CODE_API_KEY_HELPER_TTL_MS` (+ settings key `apiKeyHelper`; re-run semantics not fetched), `CLAUDE_CONFIG_DIR`, `ANTHROPIC_BASE_URL`, `ANTHROPIC_CUSTOM_HEADERS` (v2.1.227+, `Name: Value` newline-separated), `ANTHROPIC_BETAS`.
- Workload identity: `ANTHROPIC_PROFILE`, `ANTHROPIC_FEDERATION_RULE_ID`, `ANTHROPIC_ORGANIZATION_ID`, `ANTHROPIC_WORKSPACE_ID`, `ANTHROPIC_IDENTITY_TOKEN_FILE` (from WIF reference); profiles in `~/.config/anthropic` (macOS/Linux) or `%APPDATA%\Anthropic`, selected by `active_config`.
- Cloud providers: `ANTHROPIC_AWS_API_KEY`, `ANTHROPIC_FOUNDRY_API_KEY`, `ANTHROPIC_FOUNDRY_AUTH_TOKEN`, `AWS_BEARER_TOKEN_BEDROCK`, `ANTHROPIC_BEDROCK_BASE_URL`, `ANTHROPIC_VERTEX_BASE_URL`, `ANTHROPIC_FOUNDRY_BASE_URL`, `ANTHROPIC_AWS_BASE_URL`, `ANTHROPIC_GOOGLE_CLOUD_*`, plus `awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh` settings; `CLAUDE_CODE_DISABLE_AUTH_REFRESH_LOCK`.
- TLS/mTLS: `CLAUDE_CODE_CLIENT_CERT`, `CLAUDE_CODE_CLIENT_KEY`, `CLAUDE_CODE_CLIENT_KEY_PASSPHRASE`, `CLAUDE_CODE_CERT_STORE`; proxy `HTTPS_PROXY` (and `CLAUDE_CODE_DISABLE_PROXY_SCHEME_REPAIR`). (The env-vars page was truncated at 100k of 195k characters, so some variables, including likely `NODE_EXTRA_CA_CERTS` handling, were not read.)
- Behaviour/enforcement flags: `forceLoginMethod`, `forceLoginOrgUUID`, `allowedProviders` (e.g. `"customEndpoint"`, v2.1.285+), `forceLoginGatewayUrl`, `CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST`, `--bare` (never reads OAuth/keychain), `claude auth login|logout|status`, `claude setup-token`.
- Note: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `apiKeyHelper` are blocked at startup when `forceLoginOrgUUID`/`forceLoginMethod` are set by managed settings (relevant if a user's machine has managed settings).

**Refresh and expiry**
- "Claude Code refreshes the profile's login automatically"; for claude.ai logins, `claude auth status --text` can show `Sign-in ends: between <date> and <date>`, and "Using Claude Code doesn't extend the login." Expired login = requests fail until `/login`. A "Remote Control session that outlives the login disconnects until you sign in again". `CLAUDE_CODE_OAUTH_TOKEN` is "a one-year OAuth token", "can only make model requests", cannot establish Remote Control or claude.ai connectors; not read in `--bare`.
- Device binding: **none documented** on the pages fetched (absence only; not evidence of absence).
- Multiple accounts on one machine: documented method is separate `CLAUDE_CONFIG_DIR` per account (each dir has its own settings, history, login). Separate dirs do not keep two Console sign-ins "without an API key" apart (stored outside the config dir).
- **Many sessions with one account / many machines**: no official guidance found in the pages fetched. The docs only describe CI use via `CLAUDE_CODE_OAUTH_TOKEN` and gateways.

**Gateway/base-URL facts** (code.claude.com/docs/en/llm-gateway*) [F]
- `ANTHROPIC_BASE_URL` points Claude Code at a gateway. Gateway must serve `POST /v1/messages?beta=true` (and optionally `/v1/messages/count_tokens`, `GET /v1/models?limit=1000`), forward `anthropic-version` and `anthropic-beta` verbatim (do not allow-list values), forward `Authorization` when authenticating upstream with the developer's claude.ai login. "When the developer authenticates with a claude.ai login ... this header [anthropic-beta] also carries an OAuth capability that the upstream requires, and stripping it fails those requests with 401."
- Setting only `ANTHROPIC_BASE_URL` (no gateway credential variable) leaves a saved claude.ai login as the active credential. While `ANTHROPIC_AUTH_TOKEN`/`ANTHROPIC_API_KEY` or `apiKeyHelper` is active, requests carry that credential instead of the login.
- Request header `x-claude-code-session-id` identifies the session at the gateway. `ANTHROPIC_BASE_URL` pointing off `api.anthropic.com` disables Remote Control (v2.1.196+).
- Anthropic "doesn't support routing Claude Code to non-Claude models through any gateway".

### 9.2 Codex [F; learn.chatgpt.com/docs/auth, auth CI guide, non-interactive, app-server]

| Topic | Fact |
|---|---|
| Storage | `cli_auth_credentials_store`: `file` (`auth.json` under `CODEX_HOME`, default `~/.codex`), `keyring` (OS credential store, fails if unavailable), `auto` (keyring else file), **`ephemeral` (in memory for the current process)**. Page does not name Keychain/Credential Manager; `keyring-store` crate exists in codex-rs |
| Sign-in modes | ChatGPT sign-in (subscription), API key, device code (`codex login --device-auth`, beta), enterprise access token (`CODEX_ACCESS_TOKEN` via `codex login --with-access-token`), workload identity (OIDC) |
| Env vars | `CODEX_HOME`, `CODEX_API_KEY` (single `codex exec`/`review`/SDK invocation), `OPENAI_API_KEY` (e.g. `codex login --with-api-key`), `CODEX_ACCESS_TOKEN`, `CODEX_CA_CERTIFICATE` (falls back to `SSL_CERT_FILE`), `NO_BROWSER` (codex-acp) |
| Refresh | Tokens refresh automatically during use; refreshed values and `last_refresh` are written back to `auth.json`. The CLI and IDE extension share cached login. Rotation semantics not described with that word, but "another machine or concurrent job rotated the token first" is listed as a reason to reseed |
| Sharing rules (quotes) | "Do not share the same file across concurrent jobs or multiple machines." "Use one `auth.json` per runner or per serialized workflow stream." "Do not overwrite a persistent runner's refreshed file from the original seed on every run." "Treat `~/.codex/auth.json` like a password" |
| Recommendation for automation | "API keys are still the recommended default for automation." ChatGPT-managed `auth.json` is an advanced option for trusted private runners |
| Admin enforcement | `forced_login_method = "chatgpt"|"api"`, `forced_chatgpt_workspace_id`; mismatch logs the user out and exits; admins can pin `cli_auth_credentials_store` and `chatgpt_base_url` |
| Host-supplied tokens | App-server `account/login/start` type `chatgptAuthTokens` (experimental) + `account/chatgptAuthTokens/refresh` server request; **this is the intended lease interface** |
| Base URL | `openai_base_url`, `model_providers.<id>.base_url`, `chatgpt_base_url` [F for the last as an admin-pinnable key; others S] |
| Headless | copy `~/.codex/auth.json`, or forward localhost callback port 1455 over SSH |

### 9.3 OpenCode [F partial]
Credential management is an HTTP resource (`/api/credential`, integration connect types `key`, `external`, `oauth`, `command`); provider keys can come from env lists (`env` per provider, `OPENROUTER_API_KEY`, `AWS_BEARER_TOKEN_BEDROCK`), `{env:VAR}` substitution; `baseURL` per provider; `opencode debug paths` reveals data/config dirs. On-disk auth file path and encryption **not found in fetched pages** ([B]: `auth.json` under the XDG data dir).

### 9.4 What this means for lease injection (technical, no policy view)

| Agent | Best memory-only injection | Second-best | Notes |
|---|---|---|---|
| Codex | App-server `chatgptAuthTokens` (host owns tokens, answers refresh) or `CODEX_API_KEY` per process | `ephemeral` store + `login --with-access-token`; proxy via `responses-api-proxy` | Experimental flag; verify on each release |
| Claude Code | Loopback proxy via `ANTHROPIC_BASE_URL` + dummy `ANTHROPIC_AUTH_TOKEN` (real credential held only by daemon) | `CLAUDE_CODE_OAUTH_TOKEN` env on child only; `apiKeyHelper` script that asks the daemon over a Unix socket/named pipe (re-run on TTL); per-session `CLAUDE_CONFIG_DIR` with `.credentials.json` (on disk, not memory-only) | Env vars are visible to the same user's other processes (Linux `/proc/<pid>/environ`, Windows token/PEB read, `ps eww` on macOS) [B]; agent can print its own env; proxy removes that exposure |
| OpenCode | Provider `baseURL` to the proxy + `env` var holding a dummy key; or `/api/credential` POST at session start | `{env:VAR}` | Needs spike |
| ACP agents | Pass env at adapter spawn; for Codex use adapter's gateway-auth capability | | Same as underlying agent |

---------------------------------------------------------------------------------------------------

## 10. Local credential-injecting proxy in Rust

| Option | Version / date | Facts | Fit | Tag |
|---|---|---|---|---|
| `hyper` + `hyper-util` (+ `axum` or `reqwest`/`hyper-rustls`) | hyper 1.13.0 / 2026-11-23, 1.18B dl | Low-level HTTP/1+2 server and client; SSE passthrough is straightforward streaming of body frames | **Best** for a purpose-built loopback proxy | [F] |
| `pingora` | 0.9.1 / 2026-11-03, 10.1M dl, 28,060 stars, 334 issues | Cloudflare's proxy framework; powerful, heavy; Windows support is not a goal [B] | Overkill; fails the "every OS" requirement | [F] stars, [B] Windows |
| `hudsucker` | 0.25.0 / 2026-07-15, 640k dl, 393 stars, 16 issues | MITM HTTPS proxy with CA generation | Not needed (base-URL redirect avoids MITM) and adds CA trust problems; only for tools that ignore base URLs | [F] |
| Codex `codex-network-proxy` | unpublished | HTTP+SOCKS5 policy proxy, optional MITM with in-memory CA key; domain allow/deny; limited (read-only) mode | Reference design for egress policy | [F] |
| Codex `codex-responses-api-proxy` | unpublished | Strict `POST /v1/responses` forwarder, key from stdin | Direct model for the OpenAI API-key path | [F] |
| Claude `@anthropic-ai/sandbox-runtime` proxy | npm, research preview | Domain-allowlist proxy, optional `network.tlsTerminate` experimental ("credential masking requires" it) | Reference | [F] |
| LiteLLM and similar gateways | Python | Documented by Claude and Codex docs as compatible gateways | Not Rust; extra runtime | [S] |

Does each agent support pointing its base URL at a local proxy? [F unless noted]
- **Claude Code**: yes, documented (`ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN`, `apiKeyHelper`, `ANTHROPIC_CUSTOM_HEADERS`). Must forward `anthropic-beta`/`anthropic-version`; `x-claude-code-session-id` lets the proxy attribute traffic. Loopback `http://127.0.0.1:port` is permitted by the variable (the docs show gateways generally; plain-HTTP loopback to be confirmed in the spike). `allowedProviders: ["customEndpoint"]` can force this on managed machines. Remote Control is disabled off-Anthropic URL.
- **Codex**: yes (`model_providers.<id>.base_url`, `openai_base_url`); set in user-level config or by `-c` overrides, since project config is ignored for these keys [S]. Official `codex-responses-api-proxy` exists as a precedent.
- **OpenCode**: yes per provider `settings.baseURL` (documented example is a proxy for `anthropic`); "a field only works if the selected package supports it".
- **ACP adapters**: inherit from the underlying agent; `codex-acp` also accepts client-provided custom gateway auth.

### Table: proxy

| Need | Best option | Version / date | Maturity | What is missing | Verdict |
|---|---|---|---|---|---|
| Loopback proxy that holds the lease, injects the real credential per session token, streams SSE, meters usage, enforces revoke | `hyper` 1.13 + `rustls` + `reqwest`/hyper client | 1.13.0 / 2026-11-23 | Foundational | Everything product-specific: token-to-lease map, header rewrite incl. `anthropic-beta` OAuth value, token refresh, 401 handling, per-session metering/limits, revoke-closes-streams, Windows named-pipe/loopback binding rules | **BUILD OUR OWN** (T2) on hyper |

---------------------------------------------------------------------------------------------------

## 11. Recommended crate stack

| Layer | Choice | Pin / note |
|---|---|---|
| Runtime | `tokio` | |
| Process tree | `process-wrap` 11.x (tokio, `ProcessGroup`/`ProcessSession` on Unix, `JobObject` on Windows) + `nix` 0.32 + `win32job` 2.1 (+ `windows-sys`) | |
| Limits | own `limits` module: `cgroups-rs` 0.5 / systemd-run (Linux), `win32job`+`windows-sys` (Windows), `sysinfo` 0.40 poll+kill and rlimits (macOS) | |
| Telemetry of procs | `sysinfo` 0.40 | |
| Agent drivers | ACP: `agent-client-protocol` 5.6.x (+`-http` if remote); Claude: `claude-codes` 2.1.x types + own IO loop; Codex: `codex app-server` + types from `generate-json-schema` (or `codex-codes`); OpenCode: ACP first, OpenAPI-generated client second | behind one `AgentDriver` trait |
| MCP | `rmcp` 3.x server (streamable HTTP loopback + stdio shim), `agent-client-protocol-rmcp` where ACP is used | |
| PTY | `portable-pty` 0.9 + `vt100` 0.18 | tokio bridge; xterm.js in the browser |
| Git | `git` CLI (+ optional `gix` 0.91 read-only) | |
| Proxy | `hyper` 1.13 / `hyper-util` + `rustls` | |
| Secrets in memory | `secrecy`/`zeroize` [B], `memsec` or OS `mlock`/`VirtualLock` [B], core-dump disable (`setrlimit RLIMIT_CORE=0`, `PR_SET_DUMPABLE`, Windows WER exclusion) [B] | verify no swap leak |
| Broker transport | `tokio-tungstenite` / `axum` WebSocket or HTTP/2 [B]; auth with mTLS or signed tokens | |
| Keychain (only for the daemon's own device key, not the lease) | `keyring` 4.2.0 / 2026-08-29, 43M dl | |

Reference vendored/optional: pinned git dependency on `openai/codex` leaf crates (`windows-sandbox-rs`, `linux-sandbox` binary, `network-proxy` design) only after an API-surface audit.

---------------------------------------------------------------------------------------------------

## 12. Tools to build, ranked by risk (highest first)

Sizes are rough Rust lines of production code, excluding tests; assume tests double it.

**T1. Lease client and credential injector ("LeaseManager" + per-agent injectors)** - risk: very high (undocumented behaviour, security, vendor changes).
Daemon component that requests a lease from the broker's vault per task, keeps secrets in zeroizing memory-locked buffers, renews/revokes, and adapts to each agent: (a) Codex app-server `chatgptAuthTokens` login plus refresh-request responder, or `CODEX_API_KEY`; (b) Claude env/`apiKeyHelper`/proxy modes; (c) OpenCode env/baseURL. Handles expiry races, revoke while a turn is streaming (kill or drain policy), crash cleanup (nothing on disk, nothing in env of long-lived processes), and per-session audit. About 2-3.5k lines plus a spike-driven matrix of agent versions.

**T2. Loopback credential-injecting proxy** - risk: high.
Hyper-based reverse proxy bound to 127.0.0.1 (random port or per-session Unix socket/named pipe where the agent allows), authenticates each session by a random dummy token (and `x-claude-code-session-id`), swaps in the leased credential and the headers the upstream requires (including the OAuth `anthropic-beta` value if the lease is an OAuth token), streams SSE both ways, retries 401 once after asking T1 for a refresh, meters tokens/cost per session, enforces per-session rate/budget limits, closes streams on revoke, and refuses non-allow-listed paths (like `codex-responses-api-proxy`'s strictness). About 1-1.8k lines. Open question: whether Anthropic's API accepts a subscription OAuth bearer from a non-Claude-Code client at all, and whether doing so matches the vendor's documented mechanisms; the spike must establish the technical behaviour only.

**T3. Cross-OS limits and sandbox layer ("Jail")** - risk: high.
Trait with three back-ends: Linux (cgroup v2 via `cgroups-rs` or `systemd-run`, rlimits, optional bubblewrap/Landlock), Windows (Job Object limits, optionally restricted tokens/AppContainer; evaluate reusing Codex `windows-sandbox-rs` as a leaf crate), macOS (Seatbelt profile via `sandbox-exec` [B: deprecated but used by both Codex and Claude] + poll-and-kill memory/CPU enforcement + rlimits). Provides wall-clock, memory, CPU, pids, open-files, disk quota (worktree size watcher), and network egress policy (route through T2 so egress allow-lists share code). About 2-4k lines.

**T4. Agent event normaliser and session state machine** - risk: medium-high.
Maps Claude stream-json, Codex app-server notifications and ACP `session/update` into one internal event schema (steps, tool calls, diffs, approvals, usage, errors), with reconnect/replay offsets for the broker stream, durable local buffer (SQLite/append-only log) so broker outages do not lose steps, and the supervisor state machine (starting, running, awaiting-approval, interrupted, resuming, crashed, revoked). Must tolerate protocol drift (unknown fields preserved raw). About 2-3k lines plus golden fixtures per agent version.

**T5. Permission broker** - risk: medium.
Single place where Claude `PermissionRequest`/`--permission-prompt-tool`/control-request `can_use_tool`, Codex `item/permissions/requestApproval`, and ACP `session/request_permission` become one approval flow routed to the communicator agent or a human, with timeouts, default-deny, and policy rules (`--permission-prompts none` equivalent). About 0.8-1.5k lines.

**T6. Peer-tools MCP server** - risk: medium.
`rmcp` streamable-HTTP server in the daemon exposing tools like `peer.list`, `peer.send`, `peer.call`, `communicator.ask`, relayed over the broker; session identity from per-session bearer token; also a stdio shim and MCP-over-ACP path; honours Claude's `_meta["anthropic/requiresUserInteraction"]` for gated tools. About 1-2k lines.

**T7. Remote-terminal service** - risk: medium.
`portable-pty` + tokio bridge + `vt100` snapshot + WebSocket protocol (binary data, JSON control for resize/signal), ring buffer replay, backpressure, auth via broker-issued short tokens, ConPTY quirks, kill-tree through `process-wrap`. About 1.2-2k lines.

**T8. WorktreeManager** - risk: low-medium.
`git` CLI wrapper described in section 8. About 0.5-0.9k lines.

**T9. Driver contract tests and version matrix** - risk: medium (process, not code).
Nightly job that runs each supported agent version through the same scripted scenario (prompt, tool call, approval, interrupt, resume, crash) and records protocol drift; the same pattern `claude-codes` uses. About 0.5-1k lines plus CI.

Not worth building: own ACP implementation (use SDK), own MCP implementation (use rmcp), own PTY layer (use portable-pty), own process-group code (use process-wrap), a MITM proxy (hudsucker not needed).

---------------------------------------------------------------------------------------------------

## 13. The lease spike: what to test

Goal: decide (1) can a per-session credential be injected without disk and without the agent process holding the durable secret, and (2) can two machines use the same account concurrently. Use a throwaway test account for every experiment. Record exact agent versions; rerun on each upgrade.

### 13.1 Setup
- Test matrix: macOS (arm64), Windows 11, Ubuntu; Claude Code (latest, plus one older), Codex (rust-v0.172.0 and one older), OpenCode (latest).
- Instrumentation: a throwaway "spy" HTTP server and a logging reverse proxy (hyper) to capture headers (never log secrets in clear; hash them), plus `fs_usage`/`strace`/Process Monitor to catch credential file and Keychain access, plus `lsof`/`procmon` for environment exposure.

### 13.2 Single-session injection experiments

**Claude Code**
1. Baseline: log in normally, `claude auth status --text`, record where the secret lives per OS (Keychain item names, `.credentials.json`), expiry lines (`Sign-in ends`). Confirm third-party claim of access-token lifetime, token endpoint, and `claudeAiOauth` shape by reading (in a throwaway account) and noting only structure.
2. `CLAUDE_CODE_OAUTH_TOKEN` in the child env only, **fresh empty `CLAUDE_CONFIG_DIR`** and `HOME`: does `claude -p` run? Does it write anything (files, Keychain) during/after the run? Which files appear? Does the token survive after 24 h and across 50 sessions?
3. `ANTHROPIC_BASE_URL=http://127.0.0.1:P` + `ANTHROPIC_AUTH_TOKEN=dummy` against the logging proxy forwarding to api.anthropic.com with the leased credential: (a) lease type = Console API key; (b) lease type = OAuth bearer from setup-token; (c) OAuth bearer from `/login`. Record which are accepted, which headers are needed (`anthropic-beta` OAuth capability, `anthropic-version`), whether HTTP loopback is accepted, what happens on streaming, on `/v1/models`, and on token expiry mid-stream.
4. `apiKeyHelper` pointing at a helper that reads from the daemon over a Unix socket/named pipe: does it accept the OAuth bearer as the "key"? Re-run frequency vs `CLAUDE_CODE_API_KEY_HELPER_TTL_MS`; what happens when the helper fails mid-turn (docs: failure within three attempts).
5. Leak checks: with the token in env, can the agent's Bash tool print it (`env`)? Can a sibling process of the same user read it? Repeat with the proxy design (child has only dummy token). Does Claude's transcript, `--debug` log or telemetry ever contain the credential?
6. Revocation: revoke the lease at the daemon while a request is streaming and while idle; observe exit codes, `api_retry` events (`authentication_failed`), whether the CLI retries forever, and whether the session can `--resume` after a new lease. Confirm SIGTERM/SIGINT behaviour with in-flight tool calls.
7. `--bare` + `ANTHROPIC_API_KEY`: confirm it does not read Keychain/OAuth (docs say so) and compare startup time against non-bare (headless faster start).
8. Concurrency on one machine: 10 sessions with 10 distinct `CLAUDE_CONFIG_DIR` and one shared lease (via the proxy), watch rate-limit errors (`rate_limit` category in `api_retry`), cost reporting, and whether `~/.claude.json` locking (`CLAUDE_CODE_CONFIG_LOCK_WAIT_MS`) causes contention if config dirs are shared.

**Codex**
9. `codex app-server` over stdio with `capabilities.experimentalApi=true`; `account/login/start` type `chatgptAuthTokens` with a token from a throwaway account. Verify: no `auth.json` written, no Keychain write (use `cli_auth_credentials_store=ephemeral` as a control), `account/read` shows the account, a turn completes.
10. Force a 401 (use an expired/garbage token) and confirm the `account/chatgptAuthTokens/refresh` server request arrives, measure reply deadline (about 10 s documented), and what happens if the broker is slow or answers with an error.
11. Same with `CODEX_API_KEY` and with `responses-api-proxy` in front (dummy key to the agent).
12. `codex exec --ephemeral` with `-c model_providers...base_url` to the logging proxy: verify headers and that project-level config cannot override our provider (plant a hostile `.codex/config.toml` in the worktree and check the keys are ignored; also check whether a project `.codex` can add `mcp_servers` or hooks that exfiltrate env/credentials).
13. Sandbox modes per OS: `--sandbox workspace-write` on macOS/Linux/Windows; measure that the sandboxed process cannot read the credential from the daemon (env, files) and cannot reach network except via the proxy.

**OpenCode**
14. `opencode --standalone`/`serve` bound to loopback: set provider `baseURL` to the proxy and key via env; verify no credentials are written to its data dir; check `POST /api/credential` behaviour (does it persist on disk and where, per OS).

### 13.3 Two-machines-one-account experiments

For each of Claude (OAuth login and setup-token), Codex (ChatGPT login via `chatgptAuthTokens` and via `auth.json`), and API-key control:
15. **Concurrent refresh**: machine A and B each get the same refresh token chain (A by login; B by copying credentials, for Codex copying `auth.json` exactly as the docs warn against, to observe the failure mode). Run both for 24+ hours across several access-token expiries; log the first refresh failure, error text, and whether the other machine's token is invalidated (rotation). Hypothesis from docs: Codex refresh tokens rotate, breaking the loser.
16. **Single refresher design**: only the broker vault refreshes; machines receive short-lived access tokens only (Codex `chatgptAuthTokens` fits natively; Claude via proxy). Run A and B concurrently for 48 hours; measure refresh count, any 401 bursts, any account-level throttling or session invalidation messages, and whether usage from two IPs/devices triggers extra verification. Record `Sign-in ends` windows and verify what happens at the hard end (the docs say usage does not extend it): can the vault re-authenticate unattended, or does a human browser login become a required recurring event?
17. **Device binding probe**: move a credential from machine A to B (fresh machine id, different OS); check for any device/OS-specific validation; run `claude auth status`/`account/read` on B.
18. **Rate/quota behaviour**: 1 vs N concurrent sessions on the same account; collect `account/rateLimits/read` (Codex) and Claude `rate_limit` errors, `anthropic-ratelimit-*` response headers at the proxy (if present) to learn whether quota is per-account, per-device or per-session, so the daemon can budget by lease.
19. **Clock skew/offline**: broker unreachable for 10 minutes mid-session: does the agent survive until the access token expires? Decide the lease TTL and whether TTL < access-token life (clean) or equal (races).
20. **Crash safety**: kill -9 the daemon and the agent; confirm no credential residue (disk, Keychain, env of orphan processes, core dumps, swap) on all three OSes; confirm worker restart reconciles and the broker revokes.

### 13.4 Exit criteria
- Per agent: a recorded "injection mode" ranking (A preferred, B fallback) with the exact version range tested; any dependency on experimental flags listed.
- A yes/no with evidence on: memory-only injection; agent never sees durable secret (proxy mode); refresh handled by one owner; two-machine concurrency (safe only via single-refresher or not at all); what the lease TTL should be; how revoke behaves mid-stream.
- A list of vendor-doc statements the product depends on (quoted verbatim in the spike report) so product/legal can review them separately; this research makes no legal assessment.

---------------------------------------------------------------------------------------------------

## 14. Open questions and caveats

- Several vendor doc pages were truncated by the fetch tool (Claude env-vars at 100k/195k chars, settings-reference at 100k/462k, hooks at 100k/301k, Codex app-server at 160k chars though the auth section was read via offset). Not every variable or setting is covered; `apiKeyHelper` TTL semantics and the PermissionRequest decision schema were not read.
- Codex `config-reference` could not be fetched (404 on the guessed URL); `model_providers.*` keys come from search snippets. Verify at developers.openai.com/codex/config-reference.
- OpenCode docs: credential file path, `opencode serve` flags, `OPENCODE_SERVER_PASSWORD` and `opencode acp` were not confirmed from primary pages.
- Claude Keychain service name and token lifetime are third-party observations only.
- GitHub license for `rmcp` shows NOASSERTION in the API; confirm from the crate's `Cargo.toml` and the repo LICENSE before adoption.
- All version numbers move fast (Claude Code 2.1.3xx, Codex 0.17x, ACP SDK 5.x, rmcp 3.x); the plan must include pinned versions plus a nightly compatibility job (T9).
