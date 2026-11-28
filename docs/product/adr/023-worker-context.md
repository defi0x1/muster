# ADR-023: A worker can own an optional context

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

Some workers have a role, for example a reviewer, that every new session on them should know.

## Decision

A worker can have a context: text set on the website, a file on the worker, or both. New sessions start with the website text, then the file, then their own session context, then the task goal. A change applies to new sessions only. Empty means a general worker.

## Consequences

- The context file is a persistent injection channel (T-03); the security review rules for it apply.
