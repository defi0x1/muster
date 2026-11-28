# ADR-021: Sessions on the person's own workers can talk to each other by default

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner, reversing the security review recommendation.

## Context

The security review recommended deny by default (T-01, confused deputy). The owner wants workers to review and help each other without setup.

## Decision

Calls between sessions on the person's own workers are allowed by default. The broker still sets the caller identity and writes every call to the audit log. Setup can close it in Settings, Policy, and mark protected labels (prod-db, vpn) that ask first.

## Consequences

- Risk T-01 is accepted for the MVP.
- Caller identity binding (T-06) is still required before any worker-to-worker call is built.
