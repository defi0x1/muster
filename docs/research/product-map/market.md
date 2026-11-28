# Parked: market, pricing and go-to-market

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

Parked by the team until the product shape is settled. These are findings from the business research track. Prices are proposals to test with design partners. The tiers below replace the earlier enterprise-first tiers, because the product now looks like a personal and small-team tool first.

### Who buys, if it goes enterprise later

Companies with 1,000 to 20,000 developers in regulated or IP-sensitive sectors, already running two or more coding agents on mixed macOS, Windows and Linux hosts.
- **Champion:** Platform Engineering or DevEx
- **Economic buyer:** VP Engineering or CTO
- **Veto:** CISO and AppSec
- **Co-sponsors:** FinOps, Compliance

### Pricing lesson

GitHub announced a per-minute charge on self-hosted runners for 2026 and postponed it after backlash. Charge per active developer, never per minute or per worker, and pass LLM cost through at cost.

Free

### Open-source core

Worker, protocol and a single-user self-hosted broker under a permissive license. Hosted free tier: 1 user, 2 workers, metadata-only relay, 2 concurrent sessions.

Pro · ~$8–12 / mo

### Unlimited workers

Push notifications, the remote shell, files and ports relay, and encrypted session history. Anchored to Tailscale Standard ($8) and Zed Pro ($10).

Team · ~$15–20 / user / mo

### Shared repos and roles

Shared session visibility, roles, basic audit export and shared secret manifests. Enterprise items (SSO, SCIM, SIEM, policy packs, HA, air-gapped builds) wait until a paying team asks. Users bring their own model subscriptions, so the margin is the relay, not tokens.

### First 90 days

Days 1–30

Ship the open core with a 15-minute first agent run, a public threat model and a security whitepaper. Recruit 8–10 design-partner prospects.

Days 31–60

Sign 3–5 free six-month pilots. Ship SSO and audit export. Instrument activation.

Days 61–90

Convert one or two to paid. Publish a governing-coding-agents guide. Run a pentest and SOC 2 readiness check.

### Business risks
- **Vendor bundling.** Stay neutral across Claude, Codex and OpenCode and lead with cross-vendor audit and policy.
- **Security review friction.** A broker holding credentials is a target. Publish the threat model and keep credential lifetimes short.
- **Licensing backlash.** Keep the core permissive and fix the open and paid line early.
- **Gateway commoditization.** Sell the runner, Git issuance, policy and audit together, and sit on top of LiteLLM or similar.

### Success metrics
- First agent run within 24 hours of install
- Second worker added within 7 days
- Weekly active agent-hours and active developers
- LLM spend avoided through budgets and routing
- Pilot-to-paid conversion

### Evidence ledger

How much of this page rests on fetched sources. Treat the unverified rows as hypotheses.

| Track | Basis | Trust |
|---|---|---|
| Protocols (ACP, MCP, A2A, OTel) | ACP and MCP primary pages fetched; A2A, OTel and gateway notes from search snippets | Medium–high |
| Second round: topology, coordination, storage, UX, safety and pricing, provider integration | Most claims come from pages read in full. Some figures went through a page summarizer and should be re-checked at the source. Several 2026 security incidents and enforcement dates came from search snippets only. Pricing pages for Orca, Conductor and Replit could not be read. | Medium |
| Competitors | Claude Code, Cursor, Copilot, Coder and Codex docs read or searched; Warp, Devin, Factory and orchestrators mostly unverified | Medium |
| Enterprise security | Two searches (Claude Code managed settings, GitHub runner hardening); sandbox, SPIFFE, Cedar and compliance items from background knowledge | Medium |
| Developer workflows | Three searches, no pages fetched; scenarios and ranking are synthesis | Hypothesis |
| Business and pricing | Three searches, snippets only; price points are proposals; survey figures are vendor-run | Hypothesis |
