# ADR-019: The Git proxy is a transparent smart-HTTP proxy

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner, over an SSH key on the broker.

## Context

Workers must never hold a GitHub token, and the ref policy must be enforced before a push reaches GitHub. SSH cannot have a credential injected into the stream, so it would need a bare repository on the broker.

## Decision

The Git proxy reads the ref commands at the start of a push, applies the ref policy, then forwards the stream to GitHub with the installation token added. There is no repository on the broker. The broker revokes the installation token when the task ends (Recommended; SP-6 checks the call).

## Consequences

- The ref parser handles raw worker data, so it gets a fuzz target (T-17).
- Checks that need pack contents (force push, workflow paths, blob size) depend on what SP-6 shows can be read from the pack.
