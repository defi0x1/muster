# ADR-004: The person talks to one worker or session by typing @name in chat

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

With several machines and sessions, the person needs a direct way to reach one of them without leaving the chat.

## Decision

Typing `@name` (a worker or a task id) in the chat sends the message to that target. The communicator relays it. A sleeping target gets the message queued. See flow F-4 and R-10, R-11.

## Consequences

- One chat stays the single place to work.
- Every @message is relayed, so it is visible in the agent message list and the audit log.
- Requires message queuing for asleep targets, which ties into the Open sleep/wake decision (SP-3).
