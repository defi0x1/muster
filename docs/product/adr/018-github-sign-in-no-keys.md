# ADR-018: Sign in with GitHub, install the App in the same flow, no SSH or personal keys

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table. Decided 2026-11-27 by the owner.

## Context

A separate Connect GitHub step and any key the person must create or copy add friction and risk.

## Decision

The person signs in with GitHub. Signing in and installing the Muster GitHub App on the chosen repository are one flow. No SSH keys, deploy keys or personal access tokens. Pushes go over HTTPS with a short-lived installation token held only by the Git proxy.

## Consequences

- Extends ADR-007.
- GitHub becomes the root of trust, so sensitive actions are recommended to need a passkey too.
- Whether user authorization during install gives one smooth flow is checked by SP-6.
