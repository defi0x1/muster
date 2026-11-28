# Product map (Agent Runner Mesh)

- **Question:** what should a tool that runs coding agents on a person's own machines be, who
  else does it, and what should the first build contain?
- **Date:** the first and second research rounds, 2026-11-25 to 2026-11-26. Team notes last
  updated 2026-11-25; the page marked itself superseded in part on 2026-11-27.
- **Source:** the "Agent Runner Mesh Product Map" page,
  <https://claude.ai/artifact/75Egu1rQN4WZ9ynddJvZew>, converted to Markdown on 2026-11-29.
  The text is kept as written, including the old words (machine, Concierge, merge request).

## Short answer

A personal tool first: one person, one repository, a chat with an agent as the main way to work,
and a broker that is plumbing, not a language model. Every task comes back through Git, large
files stay outside Git, and agents reach each other only through the broker.

## What was decided from it

The decisions this research led to are rows in the Decisions table of
[`docs/product/spec/SPEC.md`](../../product/spec/SPEC.md), each with an ADR in
[`docs/product/adr/`](../../product/adr/README.md). Those win over anything here. Several
recommendations on this page were later reversed. For example:

- The broker now keeps a vault and lends a login (ADR-006, ADR-026). This page says it never
  holds a subscription login.
- Peer calls are open by default (ADR-021). This page recommends hub-and-spoke.
- The agent runs in a pty with hooks (ADR-016). This page recommends ACP over stdio, or native
  drivers (Agent SDK, stream-json) behind one event schema.

## Files

| File | Holds |
|---|---|
| [overview.md](overview.md) | The tagline, the three research pillars, the 13 feature pillars with counts |
| [team-notes.md](team-notes.md) | The team's log: shape of the product, decisions, assumptions to confirm, requirements, proposed designs, open questions, research findings, onboarding and merge-request protocols |
| [design-options.md](design-options.md) | Each team decision against the evidence (keep, adjust, defer), and the alternatives compared: topology, coordination, large files, task model, safety, sleep, smallest build, broker visibility, where the chat agent runs, ACP, provider terms |
| [wire-design.md](wire-design.md) | The three task scenarios from the page's stepper, and the recommended wire design |
| [feature-catalog.md](feature-catalog.md) | All 109 features by phase and pillar, with the second round's changes applied, and the order of risk to retire |
| [landscape.md](landscape.md) | Nine competing products, eight gaps to own, features to match, positioning |
| [borrowed-ideas.md](borrowed-ideas.md) | Ideas from Orca, Conductor, the Agent Communication Protocol and other tools, and what is not worth copying |
| [market.md](market.md) | Parked by the team: buyers, pricing, tiers, the first 90 days, business risks, metrics, the evidence ledger |

## Not copied

- **The page's Spec tab.** It is the 2026-11-26 version of the spec (F-1 to F-7, R-01 to R-14).
  The current spec in `docs/product/spec/` replaced it, and a second copy with different decisions
  would be mistaken for the real one.
- **The clickable prototype.** It was replaced by the one in `docs/product/prototype/`.

The other artifact the owner named, <https://claude.ai/artifact/ARrjNPHiq8nMpgBmyJFVk4>, is the
built Muster prototype. It matches `docs/product/prototype/prototype.built.html`, so nothing was
copied from it.
