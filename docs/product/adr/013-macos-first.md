# ADR-013: Build for macOS first

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

The first build has to work end to end on the owner's Mac. Windows is the largest part of the sandbox work (WSL2 or native, token and WFP sandbox, service, tray, signing) and Linux adds its own sandbox.

## Decision

Build for macOS first: Seatbelt sandbox, launchd service, menu bar app and the macOS install command. Linux and Windows come after macOS works end to end. Platform-specific code sits behind traits so the other systems can be added without changing the core.

## Consequences

- The first build is smaller and can be tested on one computer.
- Windows examples in the prototype stay as design only.
- Traits for OS-specific parts are required from the start, but only where the spec names them.
