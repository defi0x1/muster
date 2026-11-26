# SP-2: Worker driving an agent

**Status:** not started  
**Unblocks:** F-2, F-3, R-04, R-11, event normaliser and driver contract tests (11b)  
**Sources:** `docs/research/rust-agents.md`, `docs/research/dev-agents.md`

## Question

Can the worker start an agent session in its own worktree, stream its steps to the broker, steer it, stop it, and run several sessions at once, for both Claude Code and Codex?

## Experiment

1. Claude Code: run the CLI as a subprocess (`claude -p --output-format stream-json --input-format stream-json`) behind our own loop; also try the ACP adapter.
2. Codex: `codex app-server` over stdio (JSON-RPC), types generated from its schema; also try `codex exec --json`.
3. For each: start in a fresh git worktree on a `mesh/<task>` branch, stream events, inject a steering note mid-run (R-11), surface a permission prompt as an approval (F-3), stop it, and kill the process tree.
4. Run 5 sessions of each in parallel on one machine and watch for config or lock contention.

## What decides it

- **Pass**: for both agents, events normalise into one shape (step, question, permission request, done, failed), steering and stop work, the process tree is gone after stop, and 5 parallel sessions do not interfere.
- **Pass**: the list of events and permission prompts each agent emits is written down as the driver contract.
- **Fail**: if an agent cannot surface permission prompts to the host, or cannot be steered mid-run, record which flows (F-3, R-11) it cannot support.

## Result

Not run yet.
