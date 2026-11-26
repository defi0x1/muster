# Build order

The order to build the "tools we write" from `docs/spec/SPEC.md`. Riskiest first, but a tool
whose design hangs on an Open question waits for the spike that answers it.
Numbers in brackets are the tool numbers in the spec.

No step here starts before the owner locks the spec and the prototype.

## Phase 0: spikes, and the harness that makes them testable

Run in parallel. Nothing in phase 1 is designed until its spike has a result.

| Work | Why now |
|---|---|
| SP-1 and SP-1b: lease mechanism | Decides the vault design, the riskiest tool |
| SP-4: relay and enrollment | Blocks onboarding (F-1) and the terminal (F-7) |
| SP-5: sandbox per OS | The only barrier between an agent and the person's files |
| SP-2: driving an agent | Blocks task dispatch (F-2) |
| SP-3: pause and resume after sleep | Decides pause versus re-queue |
| SP-6: performance between machines in different places | Decides the direct worker path, relay placement and which traffic bypasses the broker |
| simtest [9] | Fake clock and transport with a silent sleep/wake fault. Needs no spike, and SP-3 and every later resume claim are tested with it |
| SecretBuf [11] | One zeroizing secret type. Small, needs no spike, and the vault and lease code depend on it |

## Phase 1: highest risk, unblocked by the spikes

| Order | Tool | Waits for | Risk it carries |
|---|---|---|---|
| 1 | broker-vault [1] | SP-1 | A compromised broker reaches every unsealed secret |
| 2 | lease manager and per-agent injectors [1b], credential proxy [3b] | SP-1, SP-1b | Which of the two is built depends on SP-1 |
| 3 | mesh-session [2] | SP-4, SP-3, SP-6 | Blocks F-1, F-7 and resume after sleep |
| 4 | mesh-ca [6] | SP-4 | Identity of every worker |
| 5 | agent-sandbox and egress proxy [3] | SP-5 | Fails open silently if wrong; Windows is the largest part |
| 6 | event normaliser, permission broker, worktree manager, driver contract tests [11b] | SP-2 | Keeps Claude and Codex interchangeable |

## Phase 2: high risk, no Open question in the way

| Order | Tool | Risk it carries |
|---|---|---|
| 7 | git-proxy [4] | Protocol and security risk; enforces "never push to main" (ADR-008). Placement follows SP-6 |
| 8 | cas and manifest [5] | Data integrity; must never overlap Git (ADR-009). Transfers bypass the broker if SP-6 says so |
| 9 | policy-gate [7] | Allow, deny or ask on top of Cedar, approvals bound to session and command |
| 10 | audit log and audit-verify [8] | Without an anchor the broker can rewrite its own log |
| 11 | forge-github [10] | Webhooks, token cache, rate budget, merge queue |

## Phase 3: smaller tools

| Tool | Waits for |
|---|---|
| term-relay [11] | mesh-session |
| mesh-wake [11] | SP-3 |
| eventlog, svc-install [11] | nothing |
| updater [11] | signing and notarization check below; can brick machines, so it signs and rolls back |

## Checks the spec lists that have no spike yet

`docs/spec/SPEC.md` ("Spikes first") also names these. They are not SP-1 to SP-5, so they have no
folder or issue yet. Each needs one before the tool next to it is built:

| Check | Before |
|---|---|
| gix push and sparse checkout | git-ops, git-proxy [4] |
| Merge-queue API coverage in octocrab | forge-github [10] |
| Signing and notarization on macOS and Windows | updater, worker-tray |
