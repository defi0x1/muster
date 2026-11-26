# SP-1: Lease mechanism

**Status:** not started  
**Unblocks:** F-5, R-12, broker-vault (tool 1), lease manager (1b), credential proxy (3b)  
**Sources:** `docs/research/rust-agents.md` sections 13 and 14

## Question

How do Claude Code and Codex read and refresh their sign-in, and how should a machine use a lease from the vault: as a short-lived credential handed to the agent, or through a loopback proxy so the agent never sees the token? Can two machines use one account at the same time?

## Experiment

1. Desk study first: record where each agent keeps its credential per OS, how it refreshes, and every documented injection point (Claude: `CLAUDE_CODE_OAUTH_TOKEN`, `ANTHROPIC_AUTH_TOKEN`, `apiKeyHelper`, `CLAUDE_CONFIG_DIR`, `ANTHROPIC_BASE_URL`; Codex: app-server `chatgptAuthTokens`, `CODEX_API_KEY`, ephemeral store). Quote the vendor docs verbatim.
2. Run the experiments in SP-1b and collect their results here.
3. Write the decision as a spec change (Decisions table row "How a machine uses a lease" moves from Open to Decided) plus an ADR.

## What decides it

- **Decides** when, per agent, one injection mode is shown to: run with nothing written to disk or the Keychain, survive a lease renewal, and stop cleanly on revoke. The proxy mode wins for an agent if the agent works with only a dummy token; otherwise the short-lived credential wins.
- **Two machines, one account** passes only if a single refresher (the vault) keeps both machines working for 48 hours with no 401 bursts or session invalidation. If not, the spec must say one account per machine at a time.
- **Fails** (escalate to the owner) if no mode avoids writing the durable secret to the machine for an agent. Then that agent needs a different plan or is dropped from v1.

## Result

Not run yet.
