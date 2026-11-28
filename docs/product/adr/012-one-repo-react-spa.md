# ADR-012: Backend and web UI in one repository; the web UI is one React SPA

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: the owner's choice; changes the "Admin UI" row of the crate choices in `docs/product/spec/SPEC.md`

## Context

The spec proposed htmx + askama for most pages and a separate TypeScript SPA for the live terminal.
The prototype is an interactive app rather than an admin site: a live mesh graph, a streaming chat
with @mention completion, a command palette, keyboard navigation, a side panel that keeps state,
and a terminal. Doing that in htmx means two UI stacks, since the terminal needs an SPA anyway.
The broker and the UI share the wire types in `proto`.

## Decision

Keep the backend and the web UI in one repository. The web UI is one TypeScript SPA in `web/`:
Vite + React, TanStack Router and Query, xterm.js for the terminal, React Flow for the mesh graph,
CSS variables from the prototype's tokens. TypeScript types are generated from `proto` with `ts-rs`.
`broker-web` serves a JSON API, SSE for live updates and WebSocket for the terminal, and embeds the
built SPA in its binary. The tray app (tauri 2) reuses components and tokens from `web/`.

## Consequences

- One UI stack instead of two, and one commit can change the API and the screens together.
- A drift between the API and the UI fails the build, because the types come from `proto`.
- The repository gains a Node toolchain. CI needs path filters and `pnpm audit`, because cargo-deny
  and cargo-audit do not cover npm packages.
- Rendering moves to the browser. That is acceptable for a signed-in, single-person app.
- askama is no longer used.
