# F05 Lease

A session's agent needs a Claude login. Stage 1: it uses the login already on the worker's
computer, and nothing is lent. Stage 2: the broker lends its own login through a credential
proxy on `/lease/anthropic/*`; the agent gets only a random bearer bound to its session, and the
broker revokes it when the session ends, the task stops or is merged, or the worker stays away.
Stage 2 is built but off until the person stores a token, so every session today uses stage 1.

**Starts when:** `start_queued` in `crates/broker/src/relay.rs` builds a `StartSession`.

```mermaid
sequenceDiagram
    participant B as Browser
    participant V as Broker vault
    participant Rel as Broker relay
    participant W as Worker
    participant A as Agent (claude)
    participant P as Lease proxy
    participant U as Anthropic API
    B->>V: PUT /api/vault/claude {token, expires_ms}
    Rel->>V: lease_for: lendable token?
    Rel->>W: StartSession {lease: {base_url, bearer}}
    W->>A: ANTHROPIC_BASE_URL, ANTHROPIC_AUTH_TOKEN, CLAUDE_CONFIG_DIR
    A->>P: request with the bearer
    P->>U: same request with the vault token
    U-->>A: streamed answer
    Rel->>P: revoke (session end, stop, merge, worker gone)
    A->>P: next request
    P-->>A: 403 lease revoked by broker
```

## Stage 1: the worker's own login

1. `Broker::lease_for` in `crates/broker/src/lease.rs` asks `Vault::lendable`
   (`crates/broker/src/vault.rs`). With no stored token it returns no lease, whatever the
   worker's setting.
2. `StartSession` carries neither `lease` nor `lease_env`. `Login::from_start`
   (`crates/worker/src/lease.rs`) gives `Login::Own`, which adds nothing to the environment.
3. The agent finds its login under the real `HOME`, which `session_env` keeps
   (`crates/worker/src/session.rs`). Sessions started from the tab (F08) always use `Login::Own`.

## Stage 2: the broker proxy lease

1. The person runs `claude setup-token` and pastes the token in Settings > Connections:
   `PUT /api/vault/claude` (`vault_put` in `crates/broker/src/api.rs`). The vault seals it with
   XChaCha20-Poly1305 in `<data>/vault.json`, with the key in the macOS Keychain or
   `<data>/vault.key`. The token is never logged, audited or returned.
2. Each worker has an `agent_login` setting (`PUT /api/workers/{id}/settings`): `broker_proxy`
   (the default), `broker_env` or `own`.
3. `lease_for`, under the state lock, returns for `broker_proxy` a `Lease` with `base_url`
   `http://127.0.0.1:<port>/lease/anthropic` and a fresh bearer `muster-lease-<hex>` from
   `Leases::issue`, bound to the session, task and worker. Only a hash of the bearer is kept.
   For `broker_env` it returns the vault token itself as `lease_env`.
4. The worker's `prepare` makes a fresh, private `CLAUDE_CONFIG_DIR` per session
   (`prepare_config_dir`) and `Login::env` sets `ANTHROPIC_BASE_URL` and `ANTHROPIC_AUTH_TOKEN`
   (proxy), or `CLAUDE_CODE_OAUTH_TOKEN` (env), plus `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`.
5. The agent calls `/lease/anthropic/*`. `lease::proxy` refuses any request with an `Origin`,
   finds the lease by its bearer, takes one of 8 in-flight permits, drops the caller's credential
   headers, adds the vault token and the OAuth beta header, and streams the answer back.
6. Revocation: `Broker::revoke_leases` marks the lease revoked. Later requests get 403, and an
   open stream is cut. It runs on `session_ended` (reason `session.end`), `task_stop`
   (`task.stop`), `task_merge` (`task.merge`), and 60 s after a disconnect if the worker has not
   come back (`revoke_if_gone`, reason `worker.gone`).
7. `watch_vault` in `crates/broker/src/lib.rs` checks the token's end date every hour and, once
   per token, tells the website "Sign in again" when it ends within a week.

## Audit

- `lease.issue` (actor `broker`, target the session, detail `task=... worker=... mode=proxy|env`).
- `lease.revoke` (detail `reason=session.end|task.stop|task.merge|worker.gone`).
- `vault.store` (detail `days_left=<n>`), `vault.sign_in_again`.
- The proxy writes no audit line per request.

## Failure cases

- Unknown or revoked bearer: 403 `permission_error` "lease revoked by broker". Never 401, because
  Claude Code retries a 401 for about three minutes (SP-1).
- The vault token expired: 403 "no login in the broker's vault: sign in again on the website".
- More than 8 requests at once on one lease: 429 `rate_limit_error`.
- A bad token pasted in Settings: 400 with the reason.
- A browser page calling the proxy: 403 "browser origin refused".

## Differs from the spec

- Spec step 1: the broker issues a lease for every session. Built: only when the vault has a
  token; until then stage 1 for every session.
- Spec step 2: leases are short (15 minutes) and renewed while the task runs. Built: a proxy
  bearer has no expiry and no renewal; it lives until revoked. The env lease is the vault token
  itself and cannot be revoked by the broker.
- Spec step 3: revoked when the person disconnects the account. Built: there is no route to
  remove the vault token, so no revocation on that.
- The data model's Lease record (issued, expires, revoked at) is not stored; leases are in memory
  only and end with a broker restart.
- Only Claude. No Codex account (CLAUDE.md, Agents).

## Tests

- `crates/broker/tests/lease.rs`: `proxy_swaps_the_bearer_streams_and_revokes_on_session_end`,
  `task_stop_revokes_and_in_flight_requests_are_bounded`, `broker_env_sends_the_token_for_the_environment`,
  `vault_routes_are_for_the_person_only`.
- `crates/broker/src/lease.rs` unit tests: `headers_swap_the_bearer_and_merge_the_beta`,
  `revoke_by_task_ends_only_that_lease`.
- `crates/worker/tests/lease.rs`: `proxy_lease_sets_base_url_bearer_and_an_empty_config_dir`,
  `env_lease_sets_the_oauth_token_only`, `no_lease_keeps_the_own_login`.
- The end-to-end run uses stage 1 only; stage 2 is tested against a fake upstream only.
