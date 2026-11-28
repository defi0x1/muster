# ADR-011: The product is called Muster

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: the owner's choice (the spec listed the product name as not settled)

## Context

The handoff used a working name and listed the product name as not settled. The repository,
crates and the command line need a name before the workspace is created.

## Decision

The product is called **Muster**. The repository is `defi0x1/muster` (private).
Crate names use the prefix `muster-` (for example `muster-broker-core`, `muster-worker-daemon`),
because the plain names are taken on crates.io. No crate is published. The command line is `muster`.

## Consequences

- One name across the repo, crates, binaries and docs.
- Crate names are longer than the directory names under `crates/`; the directory keeps the short name.
- Every crate sets `publish = false`, so nothing reaches crates.io by accident.
