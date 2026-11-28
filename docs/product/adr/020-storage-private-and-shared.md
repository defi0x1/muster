# ADR-020: Storage combines a private area on each worker with a shared layer

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

Large files must never enter Git (ADR-009), and workers need to read each other's outputs.

## Decision

Each worker has its own storage area outside the worktree (for example `~/.muster/store`), never in Git history. A shared layer lets another worker read a file by content ID, fetched from the worker that holds it or from an optional bucket. One storage namespace per workspace.

## Consequences

- The first build needs only the worker's own area.
- Open: which files are copied to the shared layer, and what happens to a sleeping worker's files.
