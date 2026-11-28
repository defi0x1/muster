# ADR-006: Sign in once on the website; the broker keeps accounts in an encrypted vault and lends a short lease per task

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

The person has GitHub, Claude and Codex accounts. Signing in on every machine is the pain the product removes, and the GitHub App key and provider sessions are the broker's most sensitive data.

## Decision

The person signs in to GitHub, Claude and Codex once on the website. The broker stores them in an encrypted vault and issues a short lease per task, renews it while the task runs, and revokes it when the task ends.

## Consequences

- One sign-in; machines need no accounts.
- The vault becomes the highest-value target; broker-vault is ranked the riskiest tool to build.
- **Not decided here:** how a machine uses a lease (short-lived credential vs local proxy). That is Open and waits for SP-1 / SP-1b.
