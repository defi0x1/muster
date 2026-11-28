# ADR-015: Each worker chooses where its agents get their login

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

Many workers have no Claude or Codex installed or signed in. Others already have a login the person wants to keep using.

## Decision

Each worker chooses: the login lent by the broker (default) or the agent login already on that worker.

## Consequences

- How the broker lends a login (SP-1) blocks the first build.
- A worker on its own login is outside the vault's control; the website shows which source a worker uses.
- Provider terms are the owner's concern and are not tracked in the spec.
