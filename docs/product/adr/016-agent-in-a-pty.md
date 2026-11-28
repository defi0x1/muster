# ADR-016: In a terminal tab the agent runs in a pty the worker owns, and the website mirrors it

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

A log-only tab hides the real agent. The person wants to see and type into Claude Code itself, and still watch it from the website.

## Decision

The worker runs each agent in a pseudo-terminal (portable-pty, vt100). The tab shows the live agent screen. The website gets the stream for the graph, the task view and a terminal view. Viewing from the website is the default; typing from the website needs Take control and a confirmation, and is recorded. Steps, approvals and status come from a structured event channel, not from parsing the screen (SP-2).

## Consequences

- The worker keeps the current screen and a short scrollback; it sends a snapshot on open, then changes. Content passes through and is not stored.
- A permission prompt in the tab and an approval on the website must stay in sync (SP-2).
- Two people typing at once and resize are open.
