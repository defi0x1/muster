# ADR-025: The first build keeps it simple

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

The first build should prove the core loop, not every option.

## Decision

Claude and Codex only, default worker settings (slots, ports), no web IDE, one storage namespace per workspace. Other agents come later through an adapter.

## Consequences

- Resource-based worker setup, a web IDE and per-project storage are later.
