# ADR-026: A lease is a per-session bearer for a credential proxy on the broker

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table (closes the Open lease row). Decided by the spec session for the owner, from the SP-1 result.

## Context

SP-1 (`docs/projects/alpha-local/spikes/sp-1-lease-mechanism/README.md`) showed that Claude Code runs through a loopback proxy
set by `ANTHROPIC_BASE_URL` with no measurable added latency. In that setup the child holds only a
dummy bearer, and a 403 from the proxy ends the session in under a second. A 401 makes it retry for
about three minutes. A token passed in the environment also works, but any process of the same user
can read it. Two sessions on one login worked at the same time.

## Decision

Each worker has an agent login setting with three modes:
- **Broker proxy (default).** The broker hosts the credential proxy. The session's agent gets
  `ANTHROPIC_BASE_URL` pointing at the broker, a random bearer bound to the session and task, and
  `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`. The real token never leaves the broker. To revoke a
  lease, the proxy answers 403, never 401.
- **Broker env (fallback).** The access token goes in the child's environment and is never the
  refresh token. To revoke, the worker stops the process.
- **Own login.** No lease. The agent uses the login already on that worker.

The broker keeps its own long-lived token from `claude setup-token` in the vault. It never reads or
shares the owner's keychain item, so only one party refreshes a login. The vault records when the
token expires and raises a Needs you item, "Sign in again", 7 days before that date.

## Consequences

- The first build ships own login first (stage 1), then broker proxy (stage 2).
- The race between two refreshes is not tested against the owner's real login. Single-writer refresh is a design rule.
- Codex is not tested.
