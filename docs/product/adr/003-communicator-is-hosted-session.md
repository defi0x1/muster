# ADR-003: The person chats with the communicator, a Claude or Codex session run by the broker

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

Someone has to split a request into tasks and talk to sessions on the machines. ADR-002 keeps that out of broker code.

## Decision

The communicator is a Claude or Codex agent session on the built-in worker next to the website. It is part of the broker side, but it is not broker code. It talks to the sessions on the person's machines through the broker.

## Consequences

- The broker stays plumbing; the communicator can be swapped between Claude and Codex.
- The communicator needs its own lease and is subject to the same policy and audit as any session.
- Where the communicator runs is configurable (Settings: account); who hosts the broker is still Open.
