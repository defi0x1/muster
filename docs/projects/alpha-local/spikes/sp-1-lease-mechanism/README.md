# SP-1: Lease mechanism

**Status:** done (Claude Code on macOS; Codex not tested)  
**Unblocks:** F-5, R-12, broker-vault (tool 1), lease manager (1b), credential proxy (3b)  
**Sources:** `docs/research/rust-agents.md` sections 13 and 14

## Question

How do Claude Code and Codex read and refresh their sign-in, and how should a machine use a lease from the vault: as a short-lived credential handed to the agent, or through a loopback proxy so the agent never sees the token? Can two machines use one account at the same time?

## Experiment

1. Desk study first: record where each agent keeps its credential per OS, how it refreshes, and every documented injection point (Claude: `CLAUDE_CODE_OAUTH_TOKEN`, `ANTHROPIC_AUTH_TOKEN`, `apiKeyHelper`, `CLAUDE_CONFIG_DIR`, `ANTHROPIC_BASE_URL`; Codex: app-server `chatgptAuthTokens`, `CODEX_API_KEY`, ephemeral store). Quote the vendor docs verbatim.
2. Run the experiments in SP-1b and collect their results here.
3. Write the decision as a spec change (Decisions table row "How a machine uses a lease" moves from Open to Decided) plus an ADR.

## What decides it

- **Decides** when, per agent, one injection mode is shown to: run with nothing written to disk or the Keychain, survive a lease renewal, and stop cleanly on revoke. The proxy mode wins for an agent if the agent works with only a dummy token; otherwise the short-lived credential wins.
- **Two machines, one account** passes only if a single refresher (the vault) keeps both machines working for 48 hours with no 401 bursts or session invalidation. If not, the spec must say one account per machine at a time.
- **Fails** (escalate to the owner) if no mode avoids writing the durable secret to the machine for an agent. Then that agent needs a different plan or is dropped from v1.

## Result

Run 2026-11-27 on the owner's Mac (macOS 26 / Darwin 25.6, arm64), Claude Code 2.1.332, `--model haiku`, 11 model runs. Harness: `src/main.rs` in this folder (`cargo build --release`, binary `sp1-lease`). It reads the keychain JSON from stdin, keeps only `claudeAiOauth.accessToken` in memory (the refresh token is parsed and dropped, never used), and logs only `sha256:` prefixes. Every child runs with the environment cleared, a fresh empty `CLAUDE_CONFIG_DIR`, `HTTPS_PROXY` set to an in-process CONNECT logger (hosts only), and `lsof` polling for direct sockets. Codex: **not tested** (not installed).

### Verdicts

| # | Question | Verdict |
|---|---|---|
| 1 | Token from the environment | **Pass.** `CLAUDE_CODE_OAUTH_TOKEN=<access token>` works with an empty config dir. `apiKeyHelper` returning the OAuth token also works. `ANTHROPIC_API_KEY=<oauth token>` fails (`Invalid API key`). |
| 2 | Loopback credential proxy | **Pass.** Full `claude -p` turn with a Bash tool call works; child holds only a random session bearer. Added latency below noise (median 281 ms via proxy vs 284 ms direct). One leak path: without `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` the child also opens connections straight to `api.anthropic.com` (and in env mode `http-intake.logs.us5.datadoghq.com`); with it set, zero traffic bypasses the proxy. |
| 3 | Revoke | **Pass with a rule.** Mid-stream: stream cut at once, child exits 1 in 0.6 s showing `Failed to authenticate. API Error: 403 lease revoked by broker`. If the proxy answers **401**, Claude Code retries 10 more times with backoff and only exits after **184 s**. So the proxy must answer 403 (or the worker kills the process). |
| 4 | Two workers, one login, at once | **Pass** (short runs only). Two overlapping `claude -p` both succeed through the proxy and both via env. 48 h run and provider limits not tested. No refresh happened or was possible: children never got the refresh token. |
| 5 | Token written to disk | **Pass.** No copy of the access token (full value or a 16-char slice) in any file of the child's config or work dir, in any run. No keychain item added or changed (`security dump-keychain` service names before/after). The owner's keychain item kept the same hashes (access `369cf884`, refresh `86e0f3e6`) for the whole spike. |

### Q1: long-lived token from the environment

- `claude setup-token --help`: "Set up a long-lived authentication token (requires Claude subscription)". Docs (code.claude.com/docs/en/authentication, "Generate a long-lived token"), verbatim: "generate a one-year OAuth token with `claude setup-token`", "The command opens the same browser authorization flow as `/login`, and the token prints to the terminal after you approve access in the browser. It does not save the token anywhere", "It can only make model requests, so it can't establish Remote Control sessions or fetch claude.ai connectors. MCP servers you configure locally still work." and "Bare mode does not read `CLAUDE_CODE_OAUTH_TOKEN`." Not run (needs the owner's browser).
- Precedence (same page): `ANTHROPIC_AUTH_TOKEN` > `ANTHROPIC_API_KEY` > `apiKeyHelper` > `CLAUDE_CODE_OAUTH_TOKEN` > profiles > `/login`.
- Honest baseline: with `CLAUDE_CONFIG_DIR=<empty dir>` and no token, `claude auth status --text` says `Not logged in` and `claude -p` says `Not logged in · Please run /login`. The docs say the keychain entry is keyed to the config dir; this confirms the owner's item is not picked up, so no further step was needed to stop the keychain lookup.
- Commands (token never on a command line; the harness sets it in the child's env):
  - `security find-generic-password -s "Claude Code-credentials" -w | sp1-lease env --var CLAUDE_CODE_OAUTH_TOKEN -- claude -p --model haiku "say ok"` -> `ok`, exit 0, 3.3 s.
  - same with `--var ANTHROPIC_API_KEY` -> `Invalid API key · Fix external API key`, exit 1.
  - `claude -p --model haiku --settings '{"apiKeyHelper":"<helper.sh>"}' "say ok"` (helper prints the access token from the keychain) -> `ok`.
- What was tested is the 8-hour `/login` access token (`sk-ant-oat01-…`), not a setup-token. The docs say both go in the same variable; the setup-token format was not checked.
- Env exposure: `ps eww <pid>` shows `CLAUDE_CODE_OAUTH_TOKEN` to any process of the same user (checked: true). The agent's own Bash tool can read it too.

### Q2: loopback proxy

- Proxy (hyper 1 via axum 0.8, reqwest 0.12 + rustls, redirects off): accepts only `Authorization: Bearer <session bearer>`; refuses requests with an `Origin` header; strips `authorization`, `x-api-key`, hop headers; adds `Authorization: Bearer <real token>` and appends `oauth-2025-04-20` to `anthropic-beta` (Claude Code in gateway mode does not send it: `oauth-beta-added=true` on every request); forwards to `https://api.anthropic.com` and streams the body through chunk by chunk.
- Child env: `ANTHROPIC_BASE_URL=http://127.0.0.1:<port>`, `ANTHROPIC_AUTH_TOKEN=<random session bearer>`. Plain HTTP on loopback is accepted.
- `sp1-lease proxy -- claude -p "Use the Bash tool to run: echo sp1-tool-ok . Then reply with its output only." --model haiku --allowedTools "Bash(echo:*)"` -> 2 × `POST /v1/messages` 200, stdout `sp1-tool-ok`, exit 0, 4.9 s.
- Latency: `sp1-lease bench --n 15` (`POST /v1/messages/count_tokens`, warm connections, interleaved): median 284 ms direct, 281 ms via proxy. Proxy's own time (response headers vs. end of proxying) is under 1 ms.
- Bypass traffic (hosts only, via `HTTPS_PROXY` logger; `lsof` saw no other direct sockets):
  - proxy mode, default: 1-2 CONNECTs to `api.anthropic.com:443` outside the base URL (content unknown, carries only the dummy bearer at most).
  - env mode, default: ~7 CONNECTs to `api.anthropic.com:443` plus `http-intake.logs.us5.datadoghq.com:443`.
  - proxy mode with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`: **none**. No token-refresh host (`platform.claude.com`, `console.anthropic.com`) was seen in any run.
- Response headers seen at the proxy (useful for metering): `anthropic-ratelimit-unified-status`, `-7d-utilization`, `-representative-claim`, `-overage-status`, `-fallback-percentage`. Each session also sends a distinct `x-claude-code-session-id`.

### Q3: revoke

- Revoked while the child was in a `sleep 10` tool call, proxy answering 401: the next request at +5.7 s got 401; Claude Code retried at +0.6, +1.1, +2.1, +4.7, +8.8, +16.8, +37, +38, +37, +33 s (11 requests) and exited 1 after 184 s. The final message line was lost to a grep in my command; the exit code and timeline are from the harness log.
- Revoked mid-stream, proxy answering 403: the open SSE stream was cut after 1525 bytes, Claude Code retried once 0.6 s later, got 403, printed `Failed to authenticate. API Error: 403 lease revoked by broker`, exit 1. Revoke to exit: **0.64 s**.
- `sp1-lease proxy --revoke-after-secs 7 -- …` and `sp1-lease proxy --revoke-mid-stream --revoke-status 403 -- claude -p "Count from 1 to 400, comma separated, nothing else." --model haiku`.

### Q4: two workers on one login

- `sp1-lease proxy --n 2 -- claude -p "say ok" --model haiku`: both exit 0, upstream requests overlapped.
- `sp1-lease env --var CLAUDE_CODE_OAUTH_TOKEN --n 2 -- claude -p "say ok" --model haiku`: both exit 0, processes overlapped by 2.6 s.
- Children were started 0.8 s apart (the `ps` probe), so this proves overlap, not a tight race. Refresh was not tested on purpose: no child ever had the refresh token, the proxy never calls the token endpoint, and the owner's own Claude Code stayed the only refresher.

### Q5: token on disk

- Scanned every file in each child's config dir and work dir (4 to 18 files per run) for the full access token and a 16-char slice of it: zero hits in all runs, env mode included. The session bearer was not written either. With `CLAUDE_CODE_OAUTH_TOKEN`, Claude Code wrote `.claude.json`, `backups/`, `sessions/`, `projects/` transcripts, none containing the token.

### Recommendation for the Alpha

- **Loopback proxy is the default** for broker logins. The worker runs the proxy, gets access tokens from the broker over its connection, keeps them in memory, and gives each session only `ANTHROPIC_BASE_URL` + a per-session random bearer + `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`. The real token never enters the agent process, its env, `ps`, or its disk. Revoke is under a second.
- **`CLAUDE_CODE_OAUTH_TOKEN` env is the fallback** (simpler, also passes): give the child only a short-lived access token, never the refresh token. Accept that the same-user processes and the agent itself can read it, and revoke is only "kill the process" until the access token expires (up to ~8 h, no provider revoke known).
- **"Worker uses its own login"** fits as a third mode with no lease at all: start the session without `CLAUDE_CONFIG_DIR` overrides or base URL, so Claude Code uses that worker's own keychain login and refreshes it itself. The broker issues no lease and shows "own login" under Connections. Do not mix: a session either uses its own login or the proxy.

### Design rules this implies

broker-vault:
1. The refresh token never leaves the vault. Only the vault refreshes, one writer, behind a lock; concurrent callers wait for the in-flight refresh and reuse its result.
2. The vault refreshes before expiry (access token lives ~8 h) and pushes the new access token to workers; workers never call the token endpoint.
3. The `/login` session has a hard end (`claude auth status`: "Sign-in ends: between 2026-12-11 and 2026-12-14", "Using Claude Code doesn't extend the login"). The vault must warn the owner and ask for a browser sign-in on the website before then, or hold a setup-token (one year, model requests only) as the lendable credential.
4. If the broker shares the owner's own Claude Code login (as on this Mac), the broker and the owner's Claude Code are two refreshers of one login. The vault needs its own login (its own sign-in or a setup-token), not a copy of the owner's keychain item.

lease manager / credential proxy:
5. One proxy per worker, per-session random bearer, reject unknown bearer, reject `Origin`, loopback only, no redirects, strip and re-add auth headers, append `oauth-2025-04-20` to `anthropic-beta`, forward all other headers verbatim (T-09). A Unix socket is better if Claude Code accepts one (not tested).
6. On revoke: answer **403** (not 401: 401 makes Claude Code retry for ~3 minutes), cut open streams, then stop the session process.
7. Always set `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` and an allowlisted environment; give each session its own `CLAUDE_CONFIG_DIR`.
8. Read the `anthropic-ratelimit-unified-*` headers at the proxy to show usage per lease.
9. In env-token mode: access token only, never the refresh token; keep it out of argv; treat revoke as kill.

### Still unknown

- Codex: not tested (not installed).
- setup-token: not run; its token format and whether it is accepted by the proxy path the same way are assumed from the docs.
- Refresh: not tested. Whether a Claude refresh rotates the refresh token (and logs out other holders) is unknown; the design avoids the question with one refresher.
- Provider limits on concurrent use: only 2 short sessions. No 48 h run, no 10-session run, no test from two machines/IPs, and nothing on what the provider terms allow.
- What the default bypass traffic to `api.anthropic.com` is (paths are hidden in CONNECT), and whether the proxy works with a Unix socket base URL.
- Windows and Linux.
