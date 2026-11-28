# ADR-001: Personal use first: one person, one repository, chat-first

- **Date**: 2026-11-26 (Decisions table, SPEC.md changelog)
- **Status**: Accepted
- **Source**: `docs/product/spec/SPEC.md`, Decisions table

## Context

The original brief framed the product for enterprises. The team narrowed the first version to one developer who works across several of their own machines and acts as the glue between them.

## Decision

We build for one person, one GitHub repository and a handful of their own machines. Chat is the main way to work. Teams, sharing, other Git hosts, billing, a web IDE and other people's machines are out for now.

## Consequences

- A much smaller surface: no tenancy, roles or billing in v1.
- The schema still keeps `tenant_id` everywhere (see the crate map), so multi-user later is a migration, not a rewrite.
- Enterprise needs (SSO, org policy, shared machines) are explicitly deferred and may force rework.
- The note says this came from the team; the enterprise-first framing no longer applies.
