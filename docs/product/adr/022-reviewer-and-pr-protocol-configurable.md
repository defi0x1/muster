# ADR-022: Reviewer identity and pull request protocol are configurable

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

Different setups want different review rules on pull requests that agents open.

## Decision

Whoever sets up chooses. Default: the same GitHub App identity, a handoff block in the pull request description and a few state labels. A setup can add a separate reviewer identity, more labels or a merge queue.

## Consequences

- Whether the App can approve a pull request it opened is not verified.
