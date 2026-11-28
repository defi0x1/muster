# ADR-014: A worker is one muster worker process with a scope

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner. Supersedes ADR-005.

## Context

A computer may hold several projects, and the owner wants to run one worker per terminal tab while testing. Calling a worker a machine no longer fits.

## Decision

A worker is one `muster worker` process. Its scope is a whole computer (a service) or one folder (a terminal tab). It runs many sessions, Claude and Codex mixed, each with its own agent, worktree and pty. The product says worker, never machine. A computer-wide worker has no tab: the person attaches with `muster attach <session>` or watches on the website.

## Consequences

- Several workers can run on one computer, each with its own folder, key and certificate.
- Supersedes ADR-005, which defined a worker as a machine.
