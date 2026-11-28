# ADR-005: A worker is a machine that can run many sessions

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Superseded by ADR-014
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

The person's machines differ in OS, tools and power. Tying one agent to one machine would waste capacity.

## Decision

A worker is a machine. It can run many sessions at once (Claude Code, Codex, other code), each in its own worktree with its own ports and limits. A worker needs no login of its own.

## Consequences

- Parallel tasks on one strong machine.
- Credentials arrive per session through leases (ADR-006), not per machine.
- The worker must isolate sessions from each other (worktrees, ports, sandbox), which is real work (agent-sandbox, SP-5).
