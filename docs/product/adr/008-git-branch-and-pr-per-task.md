# ADR-008: Work comes back through Git: one branch and one pull request per task; agents never push to main

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

Work from several machines and agents must come back in a form the person can review and merge. This is a team must-have.

## Decision

Each task works on its own branch (`mesh/<task>`) and opens one pull request when its check passes. Agents never push to `main`. Merging is the person's action.

## Consequences

- Review, history and rollback come from GitHub for free.
- Tasks that touch the same files must be sequenced (Task: waiting for another task).
- git-proxy must enforce the ref policy so a session cannot push to `main` even if it tries.
