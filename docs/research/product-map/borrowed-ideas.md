# Borrowed ideas

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

Ideas distilled from Orca, Conductor, the Agent Communication Protocol and other tools. They are optional. “In catalog” means the Features tab already has it. “Optional” means it is not in the catalog yet and the team can pick it up or leave it.

> Evidence level: Orca and Conductor come from their own pages, which are marketing text. The protocol notes come from its docs. Conductor's pricing page and the Orca security page were not read.

### From Orca (open-source desktop app for parallel agents)

| Idea | How it fits our product | Status |
|---|---|---|
| **Bots** that start agent jobs from Slack, Linear, GitHub, Sentry or webhooks | Extends PR and issue triggers. Run each bot under its own limited identity, never a person's credentials. | Optional |
| Annotate a diff line and send the note back to the agent | Same as inline diff comments back to the agent. | In catalog |
| Send failing checks or review comments back to an agent | Same as auto-fix for CI failures and review comments. | In catalog |
| Phone companion that pings when an agent needs input and takes a reply | Push notifications from the web app cover it first. A native app is optional. | In catalog |
| Usage and rate-limit view across accounts | Show the remaining limit per login so a person can choose where to run. Skip automatic account swapping, which may breach provider terms. | Optional |
| Split panes for agent, terminal, browser and diff | A layout for the task detail screen. | Optional |
| A generic driver for any CLI agent (Orca lists 27 or more) | A plain terminal driver for agents without a native driver, next to native drivers for Claude and Codex. | Optional |
| SSH hosts as a worker type | Reach a machine that already runs sshd without installing a worker. It conflicts with the no-SSH goal, so low priority. | Optional |
| Real git worktrees usable with plain git | Matches the plan: one worktree per task. | In catalog |
| A coordinator agent that starts worker agents | Same as the communicator. Ours goes through the broker, so limits and budgets apply. | In catalog |

### From Conductor (Mac app with a hosted cloud)

| Idea | How it fits our product | Status |
|---|---|---|
| **A public API and MCP**: create workspaces, send prompts, read replies, poll status, cancel | Lets other tools and agents use the mesh as a backend. A good way to be useful next to other workbenches. | Optional |
| Webhook-triggered routines | Same family as bots. Conductor runs them with the creator's credentials, which we would not copy. | Optional |
| A planner agent that starts implementer sessions through the API | Matches the communicator and the task contract. | In catalog |
| Shared workspaces where teammates prompt one session together | Needs multi-user support. Later. | Optional |
| Start a task from an existing pull request or issue | A natural entry point that extends the triggers. | Optional |
| Edit files directly in the diff, PR checks and comment sync, stacked pull requests | Stacked merge requests fit tasks that depend on each other. | Optional |
| QR pairing for the phone | Same as pairing with a device code or QR. | In catalog |
| Publish and comment on artifacts | Extends artifact previews on the merge request. | Optional |
| Hosted workspaces that keep running when the app is closed | A hosted worker as a fallback when your own machines sleep. It departs from the “your own machines” shape and adds vendor risk, since Conductor's cloud was announced as shutting down and then reversed. Decide the shape first. | Optional, conflicts with shape |
| Fine-grained GitHub permissions and tool approval | Same as the plain-language access request and the approval inbox. | In catalog |

### From the Agent Communication Protocol (IBM, now part of A2A)

| Idea | How it fits our product | Status |
|---|---|---|
| **Await and resume**: an agent pauses for input, confirmation or an outside action, and a client resumes it | In the design as the needs-input and blocked states. A2A keeps input and authorization as separate interrupts. | In catalog |
| An agent manifest: identity, abilities, content types, status | Show each worker and agent's abilities even while the machine is asleep. | Optional |
| A run lifecycle with sessions and sync, async or streaming modes | Informs the task states. No need to adopt the protocol. | In catalog |
| Typed message parts: content, type and a URL | Use in the broker's event log so a message can point at an artifact. | Optional |
| Plain REST with an OpenAPI description | A good style for the public API. | Optional |
| Status warning | The site says it is now part of A2A under the Linux Foundation, but its pages disagree. Borrow ideas and do not build on its SDKs. Look at A2A for any external protocol. | Note |

### From other tools

| Idea | How it fits our product | Status |
|---|---|---|
| **Hooks on task events that can block** (Claude Code Agent Teams: task created, task completed, teammate idle) | Let a user script hold a task at “done” until a check passes. | Optional |
| **A judge step** at the end of each cycle, with fresh restarts (Cursor) | For long tasks, a judge decides whether to continue, and a fresh agent counters drift. | Optional |
| Effort-scaling rules (Anthropic): one agent for simple work, two to four for comparisons | Give the communicator rules for how many agents to use. | Optional |
| Takeover of a live environment, with screenshots, video and logs as results (Cursor) | Same as screen share and artifact previews. | In catalog |
| A reviewer with clean context (Cognition) | Same as cross-agent review gates. | In catalog |
| A trusted-device list and a worktree per session (Claude Code Remote Control) | Same as pairing and worktree per task. | In catalog |
| Tasks keep running when your device is closed (Claude Code on the web, Codex cloud) | On your own machines this needs liveness, leases and resume. | In catalog |

### Not worth copying
- Automation that runs on its creator's own credentials. It breaks least privilege.
- A hosted cloud as the core of the product. It adds vendor risk.
- A Mac-only core. Cross-OS is part of the point.
- Swapping between personal subscription accounts automatically. Provider terms may forbid it.
- Per-minute or per-agent-hour fees. Pricing is parked for now.

One earlier worry is gone. Orca's stance that your keys stay with you and the app does not inspect or store them now matches our shape, because the broker no longer holds model logins.
