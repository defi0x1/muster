# ADR-002: The broker (the website) is plumbing, not a language model

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

The website sits between the browser, the person's machines, GitHub and the agent providers. It could also host model logic, but that would mix trust-critical plumbing with non-deterministic behavior.

## Decision

The broker relays, keeps the vault, checks policy, records the audit log, proxies Git and stores large files. It does not run a language model itself.

## Consequences

- Broker code stays deterministic and testable (simtest can drive it).
- The security boundary is clear: the broker holds secrets and policy, agents hold none of the decisions about them.
- Anything that needs reasoning must live in an agent session (see ADR-003), which adds a hop.
