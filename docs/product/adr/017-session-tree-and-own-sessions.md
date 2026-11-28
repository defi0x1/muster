# ADR-017: Sessions form a tree, and typing into a tab is an own session with its own task

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

The person can chat with any session directly, not only through the communicator. Work typed straight into a tab must follow the same Git and audit rules as planned work.

## Decision

The communicator is the top session; worker sessions sit under it (two levels in the first build). What the person types to a session, or its outcome, is reported up to the communicator, and the person's direct words win. When an own session first changes a file, the worker creates a task of kind own session with branch `muster/<task>` and reports the paths it changes; no other task gets those paths. The result is a pull request.

## Consequences

- Replaces the earlier rule of exactly one session per task.
- Branch, pull request, permission and audit rules apply at every level.
- Subagents inside a session show only if the agent exposes structured events.
