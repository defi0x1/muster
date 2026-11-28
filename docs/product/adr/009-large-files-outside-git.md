# ADR-009: Large files live in storage that never overlaps Git

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

Tasks can produce large outputs. Putting them in Git bloats the repository; this is a team must-have.

## Decision

Large files go to a separate content-addressed object store, linked by ID from tasks and pull requests. Storage and Git never overlap.

## Consequences

- The repository stays small.
- We must build cas + manifest: pointer files, garbage collection and a rule that keeps the two from overlapping.
- Retention and per-project vs global scope are still Open.
