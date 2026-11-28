# SP-1b: Lease experiments

**Status:** not started  
**Unblocks:** SP-1  
**Sources:** `docs/research/rust-agents.md` section 13 (setup, experiments 1 to 20, exit criteria)

## Question

Which injection modes actually work for each agent, version by version, on macOS, Windows and Linux?

## Experiment

1. Use a throwaway test account for every run. Record exact agent versions.
2. Instrumentation: a logging hyper proxy that hashes secrets, plus `fs_usage` / `strace` / Process Monitor for file and Keychain access.
3. Single-session runs (research experiments 1 to 14): memory-only injection, loopback proxy with a dummy token, `apiKeyHelper`, leak checks from the agent's own shell, revoke while idle and mid-stream, ten sessions on one lease.
4. Two machines, one account (experiments 15 to 20): concurrent refresh, single refresher for 48 hours, moving a credential between machines, rate limits, broker offline for 10 minutes, `kill -9` with a check for leftover credentials.

## What decides it

- **Pass**: a results table, one row per experiment, agent, version and OS, each marked works / fails / partial with evidence (log excerpt with secrets hashed).
- **Pass**: a ranked injection mode per agent (preferred, fallback) and a proposed lease TTL relative to the access-token lifetime.
- **Fail**: any experiment that cannot be run is listed with the reason; SP-1 cannot be closed while a mode it relies on is untested.

## Result

Not run yet.
