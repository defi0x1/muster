# Design options and recommendations

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

A second research round tested each team decision against evidence and looked for better alternatives. Nothing here overrides the team: each row says keep, adjust or defer, and the team decides. Sources were read in full for most claims. Where a page was not read, the finding is marked in the research notes. The provider terms below were read from the providers' own pages.

### Each team decision against the evidence

| Team decision | What research found | Recommendation | Call |
|---|---|---|---|
| Git is a must. Workers communicate through merge requests. | Coding is the worst case for many cooperating agents. The strongest results used hierarchies and one writer per area (Anthropic, Cognition, Cursor). Using an MR as chat is slow and creates merge conflicts. | Keep Git. Use MRs for deliverables. Put state and short typed messages in a broker task board and event log. | Adjust |
| A storage layer that never overlaps Git. | A mutable shared folder needs locks and conflict rules. Agent work is task-scoped, so immutable artifacts keyed by task avoid both. | Keep the rule. Store immutable artifacts at task/<id>/<path>, show a read-only folder view, and default to the user's own bucket. | Adjust |
| Any agent can talk to any agent. | Free-for-all talk is the pattern Cognition calls a distraction. Cursor's best result had workers that do not talk to each other. | Keep it as a capability. Default to hub-and-spoke through the communicator, with rate-limited peer calls. | Adjust |
| Remote control without SSH. | Claude Code Remote Control is a plain outbound relay, so the approach works. A browser shell is a second code-execution path that bypasses the agent sandbox. | Keep, but off by default per worker, behind a fresh login and an enrolled device, with short-lived tokens. | Adjust |
| Onboard like a GitHub runner, with strict mutual authentication. | GitHub, Buildkite and Teleport agree: one-time token, a key made on the worker, a short-lived certificate. | Keep. Merge with the tunnel as one pairing flow (code or QR) with preflight checks. | Keep |
| A web IDE with a git graph. | Competitors ship diff view with inline comments, not an IDE. Attention and review are the bottleneck. | Defer. Ship diff and review first. | Defer |
| The broker configures each worker automatically. | Useful, but the first need is to check the machine is ready. | Start with preflight checks and a profile with a slot cap. | Adjust |
| A communicator the human talks to. | No source asked for an extra model hop. The complaints are about visibility, review and trust. | Keep, and test it against a plain task list. Run it as a normal agent session on a chosen worker so it rides the user's own plan, with a fallback API-key communicator in the broker for teams. Show the task list with owned paths and budgets before anything runs. Name: Concierge or Liaison. | Adjust |
| Connect many provider subscriptions. | Anthropic's legal page bars third parties from routing requests through plan credentials and from collecting or storing logins. It allows a user to sign in to the unmodified Claude Code binary with their own subscription, including on a platform that hosts it. Enforcement has been real in 2026. Remote Control itself requires a claude.ai login and rejects API keys. | Keep the goal. The worker runs the user's own unmodified, logged-in Claude Code and Codex. The broker never collects, stores or proxies a login. Offer an API-key mode for teams. | Adjust |
| A worker hosts many sessions. | More than 3 to 5 parallel writers per repo degrades results, and sessions multiply cost. | Keep the idea. Version 1 runs one worktree per task with a visible cap. | Adjust |
| The broker is a web app. Workers are personal machines. | A relay is the right base for reach and simplicity. Direct connections work roughly 70 to 90 percent of the time and fail on some office networks. | Keep. One codebase for hosted and self-hosted, with framing ready for a direct path later. | Keep |

## Alternatives we compared

### Network topology

| Option | Reach | Verdict |
|---|---|---|
| **Relay through the broker** | Works wherever HTTPS works | Start here |
| Direct peer-to-peer | About 70 to 90% direct, the rest stranded | Not alone |
| Hybrid, relay plus direct upgrade | Relay guarantees reach | Later |
| Mesh VPN (Tailscale, Headscale) | Same as hybrid | Optional |

Full end-to-end encryption is not worth it in version 1. The web page comes from the broker, so a hosted broker could still ship hostile code. The model vendor sees the code anyway. Use mutual authentication now, keep content on the worker, and offer self-hosting for people who do not trust a hosted broker.

### Agent coordination

| Option | Weakness | Verdict |
|---|---|---|
| Merge requests only | Slow, heavy, conflict-prone | No |
| Message queue only | No review gate or code link | No |
| **Hybrid** | More to build | Recommended |

In the hybrid, the broker's task board and event log hold state and messages, and merge requests carry only deliverables. Keep parallel writers at 3 to 5 per repo and split work by file ownership, not by role.

### Large files

| Option | Weakness | Verdict |
|---|---|---|
| Mutable shared folder with versions | Locks, conflicts, sleeping holders | Not for MVP |
| **Immutable artifacts per task** | No in-place edits | Recommended |
| Peer-to-peer sync | Needs peers online together | Later, LAN only |
| Git-native large objects | Still overlaps Git by path, not finished | No |

Default to the user's own bucket. Cloudflare R2 lists storage at $0.015 per GB per month with free egress, and Backblaze B2 at $6.95 per TB per month. Use presigned multipart uploads that resume, because a 10 GB file takes over an hour on a 20 Mbps home uplink.

### Where an agent's task runs

Claude Code's Remote Control already covers one agent on one machine, with outbound-only connections, auto-reconnect and trusted devices. The mesh adds what it lacks: several agents, several machines, one shared repo, and the shell, files and ports from the browser. Treat Remote Control as a possible transport for Claude, not a rival.

### Task model

A task is the unit that chat, workers and merge requests all point to. Its goal never changes. Changes show up as amendment events.

queued → claimed → working → in_review → merged side states: blocked (names the dependency) needs_input (names who is asked, with a deadline) changes_requested (capped at 2 rounds) terminal: failed · abandoned (a retry is a new task)

Contract fields: goal · owned paths · read-only paths · inputs (links) · output format · acceptance command · budget (tokens, time, review rounds) · ask-when rule

Messages: assign · claim · progress · decision · question · answer · handoff · review finding · review verdict · halt

### Safe by default on a personal machine
- Run each agent in a sandbox. Writes only to its worktree. Deny reads of ~/.ssh, cloud credentials, browser profiles and keychains.
- Clear the environment and pass an explicit allowlist. The network allowlist starts empty. No escape hatch, and fail closed if the sandbox cannot start.
- Claude Code's built-in sandbox allows broad reads by default and does not run on native Windows, so the mesh must add its own profile and label unconfined workers.
- A repo and its issue text are attacker-controlled input. A real 2026 chain (Clinejection) started from a GitHub issue title.
- Keep secrets per machine in the OS keychain, with a repo file that lists names only.
- Keep content on the worker by default. The broker sees state, timing and exit codes.

### Reliable when laptops sleep
- A session is a resumable job. The worker keeps a journal. The broker keeps the queue and idempotency keys.
- Workers claim tasks with a lease and heartbeat. After a long outage window the broker re-queues, and a retry resumes the agent session.
- Show online, sleeping and offline. Do not cancel work on one missed heartbeat. Claude's Remote Control gives up after about ten minutes, so use a longer window.
- Autostart with a per-user LaunchAgent on macOS, a logon task on Windows (services cannot reach the desktop), and a systemd user unit on Linux.
- Hold the machine awake only while a job runs. Wake-on-LAN across networks is unreliable, so skip it in the MVP.

### The smallest build that proves value
1. A single worker binary for macOS and Linux that dials out and pairs with a device code.
2. Run Claude Code in a worktree under a default-deny sandbox and stream its terminal to the browser.
3. Leases, heartbeats and resume after sleep or restart.
4. Autostart and a wake hold while a job runs.
5. A push notification when an agent is blocked or done, then a diff and test result to approve.
6. Then add Codex, the browser shell, and Windows through WSL2.

**Success test:** start a task on a laptop, close the lid, reopen it, and the session resumes with no lost output. A hostile issue title cannot read ~/.ssh.

### Should the broker be able to see your code and chats?

Because the broker is not a language model, it does not need content to do its job. Routing, queues, leases and notifications only need state and timing. That makes the options below real choices.

| Option | What the broker sees | Pros | Cons |
|---|---|---|---|
| **A. Broker stores everything** | Code, transcripts, diffs | Simplest. History and search work while machines sleep. Notifications can show detail. | You must trust the broker. A hosted broker holds your code history. |
| **B. Content stays on the worker** Recommended | State, timing, exit codes, machine names | Easy to explain and cheap to build. No large stored history to leak. Fits a broker that is plain infrastructure. | History is readable only while the worker is online. No server-side search. Notifications carry less detail. |
| **C. End-to-end encrypted content** | Encrypted blobs and metadata | History stays available and unreadable to the broker. | Most work: key pairing, key-loss recovery. The web page still comes from the broker, so a hosted broker could ship hostile code unless the client is signed. |
| **D. You host the broker** | Whatever you allow | The trust question mostly disappears. Works with A or B. | You run a server, with updates and backups. |

**Recommendation:** B by default, D as an option, and a message format that can move to C later. The model vendor sees your code anyway, so the question is only about who else does.

### Where the chat agent runs

| Option | Pros | Cons |
|---|---|---|
| **A session on a worker you choose** Recommended | Uses your own plan. Stays private. Full agent abilities. It delegates through tools: list workers, start a task, read status. | Offline when that worker sleeps. Pick an always-on machine such as a home server. |
| The broker calls a model API itself | Always on and fast. | Rejected: the team does not want the broker to be a language model. It would also meter API cost and put prompts on the broker. |

### Which ACP

| Option | Fit for us | Verdict |
|---|---|---|
| **Native drivers** (Claude Agent SDK, Codex app-server) | Best fidelity for approvals, questions and resume. | Use first |
| Zed's Agent Client Protocol | A host controls one coding agent over JSON-RPC. Adapters exist for Claude Code and Codex. Version 2 is still a preview. | Adapter for other agents |
| IBM's Agent Communication Protocol | REST for agent-to-agent calls, now part of A2A. Our messages go through the broker anyway. | Skip, borrow ideas |
| A2A | Only if outside agents must call in. | Later |

### How the broker drives the agents, and what the terms allow

| Agent | How to drive it | Watch out for |
|---|---|---|
| Claude Code | The Agent SDK or claude -p with stream-json and resume. The SDK can pause on a permission or a question for as long as needed, and a defer hook lets the process exit and resume later. | The SDK page says third parties may not offer claude.ai login. Remote Control is sanctioned but can only be viewed in Anthropic's apps, so it cannot be embedded in your UI. |
| Codex | codex app-server over stdio. It has threads, resume and approval requests, and the docs call it the interface for a deep integration in your own product. | Its network mode is experimental, and non-loopback listeners default to unauthenticated. OpenAI recommends API keys for automation. |
| OpenCode | Its HTTP server: sessions, prompt, interrupt, permission reply and an event stream. | It dropped Claude subscription login after legal requests. |
| Others | ACP adapters, as a fallback. | ACP version 2 is still a preview. |

Anthropic prohibits

Offering claude.ai login in a product, routing requests through plan credentials for users, and collecting, storing or intermediating logins or session tokens.

Anthropic permits

A user signing in to the unmodified Claude Code binary with their own subscription, including on a platform that hosts it. The platform must not modify the binary or resell usage.

Still unclear

Whether a broker that starts the user's own logged-in CLI on the user's own machine counts as routing through plan credentials. Whether many concurrent sessions count as ordinary individual use. No text covers a shared team login, which is barred.

**Recommended:** the worker starts the unmodified, logged-in binaries on the same machine, so the broker never sees a token. Do not use setup-token in the main path, because a token stored in the broker is exactly collecting and storing. Do not market the product as a way to get more usage from a plan. Ask Anthropic and OpenAI in writing before launch whether this design is acceptable.

### New questions this round raised
1. Should the broker be able to see your code and chats? Not decided. The options and a recommendation are in the card above.
2. Does any workflow need two agents editing one large file at the same time? If not, locks can go.
3. How big are the large files: gigabytes or hundreds of gigabytes?
4. Is a single writer per owned path acceptable on a monolithic repo?
5. When the broker and Git disagree about a task's state, which one wins?
6. Decided: chat with an agent is the main interaction. Keep a plain task list beside it.
7. Answered: the team has the provider information and confirms the design stays within policy.
