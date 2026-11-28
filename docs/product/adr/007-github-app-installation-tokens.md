# ADR-007: Connect GitHub as a GitHub App with short-lived installation tokens, one repository

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

OAuth user tokens are capped at 10 per user per app, and many tasks need tokens at the same time.

## Decision

GitHub is connected as a GitHub App installed on one repository. Tasks use short-lived installation tokens, which are not tied to a user.

## Consequences

- No per-user token limit; tokens expire on their own (about 1 hour).
- The App private key must live in the vault and only forge-github and git-proxy may hold GitHub credentials.
- Installation tokens act as the App, not the person; attribution in GitHub shows the App.
