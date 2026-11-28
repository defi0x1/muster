# ADR-024: The broker runs in the cloud or on the person's computer; local workers are split by folder

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

The owner wants to test everything on one Mac before hosting anything.

## Decision

The broker can run in the cloud or self-hosted. Locally, each worker can be a terminal tab in a different folder. In the first build, workers on one computer run as the same user and are kept apart only by folder, with their own key and certificate.

## Consequences

- Do not test on a repository that holds secrets.
- A stronger split (separate users or containers) comes later.
- Open: whether local mode skips the relay.
