# Competitive landscape

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

Self-hosted workers for coding agents already exist. Anthropic, Cursor, Warp, GitHub and Coder all ship a version. The openings are in what each one structurally cannot do.

> Evidence level: Claude Code, Cursor, Copilot, Coder and Codex rows come from vendor documentation. “Unverified” marks claims that were not confirmed. Re-check before using any of this in a pitch.

| Product | Control plane | Workers | Agents | Peer calls | Main gap |
|---|---|---|---|---|---|
| **Claude Code self-hosted environments** | Anthropic hosts queue and transcripts | Linux and Kubernetes emphasized | Claude Code only | No | Not available with ZDR or HIPAA. No central key vault. GitHub-centric Git. |
| **Cursor self-hosted pools** | Cursor cloud runs the agent loop | Any OS worker, Linux live workspace | Cursor only | No | Code goes to Cursor for inference. No audit log described. |
| **Warp Oz / Factories** | Warp hosts control plane | Unverified | Unverified | Unverified | Vendor control plane, enterprise only. |
| **GitHub Copilot agent + Agent HQ** | GitHub, runners via ARC | Linux x64 only | Copilot, plus Claude and Codex in preview | No | GitHub-only. Built-in firewall conflicts with self-hosted runners. |
| **Coder (Agents, AI Gateway)** | Fully self-hosted | Mostly Linux workspaces | Claude Code, Codex and its own | No | Closest rival on governance. Heavy platform, workspace-centric, not a mesh. |
| **OpenAI Codex cloud** | OpenAI | n/a | Codex only | No | No self-hosting. Proxy-gated internet only. |
| **Devin, Factory, Jules** | Vendor, some VPC options | Unverified | Own agents | Unverified | Closed, vendor-bound. Details unverified. |
| **Worktree orchestrators** (Conductor, Crystal, Vibe Kanban, claude-squad) | Local tools | Single machine | Varies | Parallel worktrees only | One machine, one user, no broker, no audit. |
| **Claude Code Agent Teams** | n/a | In-process | Claude only | Yes, Claude to Claude | Not cross-vendor and not cross-host. |

## Eight gaps to own

### 1. A vendor-neutral fleet

Every vendor runner runs only its own agent. Claude Code, Codex and OpenCode in one pool, with ACP as the contract, is open.

### 2. A control plane you host

Anthropic, Cursor and Warp keep the queue, and often transcripts or inference, at the vendor. Regulated and air-gapped buyers are left out. Verify per agent whether it accepts a custom model endpoint before promising air-gapped.

### 3. Windows and macOS workers

Copilot's agent is Linux x64 only, and Cursor's live workspace is Linux. Xcode, .NET and Windows-only toolchains are underserved.

### 4. Cross-vendor, cross-host peer calls

Nothing found that does it. Agent Teams is Claude-only and in-process. Worktree tools stay on one machine.

### 5. LLM keys that never touch workers

Coder's AI Gateway is nearest, but it is tied to a workspace platform. Budgets, model allowlists and bring-your-own models are a strong pitch.

### 6. Git-host-agnostic credentials

Claude's path leans on GitHub and GHES, and Copilot is GitHub-only. Scoped tokens for GitLab, Bitbucket, Gerrit and on-prem hosts are open ground.

### 7. One audit log across agents

Per-vendor today. A single tamper-evident log of prompts, tool calls, peer calls and Git actions is what compliance teams ask for.

### 8. Shared workspace as a primitive

Competitors give each agent an isolated session. A shared repo, shared folder and peer directory is a first-class idea here.

### Features users already love, so match them
- Outbound-only, proxy-friendly, mTLS enrollment
- Autoscaling, ephemeral runners, idle drain and resume
- Pick where a task runs from web, mobile, CLI or schedule
- Parallel isolated worktrees with a diff and PR review surface
- Custom images, lifecycle hooks, per-session credentials
- Spend limits and budgets
- IDE attach through an ACP-style API

### Positioning

“The neutral, self-hosted control plane for every coding agent: your keys, your network, your audit log.” GitHub Actions runners, generalized to agents, with the broker on your side.

Complement vendors instead of fighting them. Make Claude Code, Codex and Cursor workers first-class, so the buyer's alternative is several vendor runners with several audit trails. Do not claim novelty on self-hosted workers.

**Risks:** vendors closing gaps quickly, Coder bundling gateway plus agents, and the broker becoming a bottleneck and a target.
