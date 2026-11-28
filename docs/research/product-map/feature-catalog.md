# Feature catalog and roadmap

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

The catalog as the page showed it: the first-round list, then the second research round's phase changes and notes applied on top ("Moved from" marks a changed phase), then the features that round added. 109 features, 38 in the MVP. Source: "Brief" was in the concept, "Team" asked for in discussion, "Research" from the research tracks, "New" an idea added on the page.

## MVP (38)

One person, two machines: a task runs on the chosen worker in a sandbox and comes back as a reviewed merge request.

### Mesh & routing

| Feature | Value | Source | Note |
|---|---|---|---|
| One-connection worker enrollment | Join a host with a short-lived token and a single outbound connection, like a GitHub runner. Works behind strict proxies. | Brief | Same feature as runner-style onboarding. Pair with a device code or QR code and run preflight checks. |
| Proxy and private CA support | Workers honor HTTPS_PROXY and corporate certificate authorities, so they enroll from locked-down networks on day one. | Research |  |
| Capability labels and routing | Route by os, xcode, gpu, vpn=prod or device=ios so a Linux agent can reach the Mac it needs. | Research |  |
| Ephemeral per-task workspaces | Worktree, port allocation and env injection per task stop parallel agents colliding at runtime. | Research |  |
| Worker onboarding like a runner | An admin creates a one-time join token. The worker makes its own key pair, registers, and receives a short-lived certificate. | Team | Merge with one-connection enrollment and the tunnel into one pairing flow. |
| Worker liveness, leases and resume | Workers claim tasks with a lease and heartbeat. If a worker sleeps, the broker re-queues after a long window and the agent session resumes. | Research | Personal machines sleep, so a session must be a resumable job and not a socket. |
| Autostart and sleep holds | Start the worker at login and keep the machine awake only while a job runs, and show why. | Research | Use a per-user LaunchAgent on macOS, a logon task on Windows, a systemd user unit on Linux. |
| Preflight checks when adding a worker | Check git, signed-in agent CLIs and repo access, and run the repo's setup before a worker takes tasks. | Research | Time to first task on a second machine is the key early metric. |

### Agent runtime

| Feature | Value | Source | Note |
|---|---|---|---|
| Agent-agnostic runtime over ACP | Run Claude Code, Codex or OpenCode behind one protocol with a conformance suite per adapter. | Brief | Use native drivers for Claude (Agent SDK or stream-json) and Codex (app-server) behind one internal event schema. Keep ACP as an adapter for other agents. |
| Shared repo and shared folder | Every worker starts with the same Git repo and a shared folder for hand-off files. | Brief |  |
| AGENTS.md and org instruction layering | Org rules, repo rules and task rules are injected at session start so agents behave the same everywhere. | Research |  |
| One event schema, native drivers | Claude, Codex and OpenCode each get a native driver that maps to one internal event format for prompts, approvals, questions and results. | Research |  |

### Collaboration

| Feature | Value | Source | Note |
|---|---|---|---|
| Peer directory and call_peer tool | Agents list peers and call them like tools, while every call actually goes through the broker. | Brief | Default is hub-and-spoke through the communicator. Peer calls are rate-limited and logged. |
| Structured hand-off contract | Goal, repo ref, artifacts, result schema and acceptance tests travel together, not just chat text. | Research | Moved from V1. Becomes the task contract: owned paths, acceptance command, budget, and an ask-when rule. |
| Communicator role | One worker the human talks to. It delegates to other workers. The name is still open, and the team does not want to call it an orchestrator. | Team | The main way to work: a chat with an agent that runs as a session on a worker you choose, using your own plan. The broker is not a language model. The agent gets tools to list workers, start tasks and read status. Show the task list with owned paths and budgets before anything runs. |
| Task object | Chat, workers and merge requests are all views of one task with an immutable goal, amendments as events, evidence and cost. | Research | Without it the product reads as chat plus a shell plus a git host. |
| Verification on the worker | The worker runs the repo's tests and shows the result before a task can say done. | Research | Agents report done on code that does not compile, and same-model self-review repeats its errors. |

### Git & storage

| Feature | Value | Source | Note |
|---|---|---|---|
| Git provider adapters | GitHub, GitLab, Gitea or Forgejo and Bitbucket behind one interface. Git is a must-have, so every worker gets scoped credentials from the broker. | Team |  |
| Branch per task, worktree per session | Parallel workers never share a working directory, so they cannot overwrite each other. | Team |  |
| Merge-request messaging between workers | Workers hand over and review work through merge requests, using a machine-readable block in the description and comments. | Team | The MR carries deliverables only. Short typed messages go through the broker's event log. |
| Storage layer for large files | A shared folder for images, datasets and build output that Git handles badly. Workers read and write it the same way on every OS. | Team | Model it as immutable artifacts keyed by task, with a read-only folder view. Default to the user's own bucket. |
| Immutable storage versions | Each stored file version has a content ID. Markdown and merge requests reference it, so history lives in one place only. | New | Moved from V1. This is the core of the artifact model. Sealing happens when the task closes. |
| File-ownership planner | Assigns path globs to tasks before dispatch and warns when two parallel tasks would touch the same files. | New | Moved from V1. The broker rejects a task whose owned paths overlap a running task and serializes it instead. |
| Plain-language repo access request | Show exactly which repository permissions are requested and why, with the narrowest scope by default. | Research | Conductor drew complaints about broad GitHub access before it added fine-grained permissions. |

### Provider connections

| Feature | Value | Source | Note |
|---|---|---|---|
| Multi-provider connections | Connect API keys, cloud accounts and subscriptions from several providers, not just one. | Team | The worker runs the user's own unmodified, logged-in CLI. The broker never collects, stores or proxies a subscription login. API-key mode is the path for teams. |
| Worker login status panel | The UI shows only state for each worker: signed in or not, when the login expires, and whether it runs in subscription or API-key mode. There is no credential upload. | Research | Replaces connecting a subscription to the broker. |

### Security & governance

| Feature | Value | Source | Note |
|---|---|---|---|
| Scoped short-lived Git tokens | Tokens are minted per task for the repos and permissions needed and expire in minutes. Works with GitHub, GitLab, Bitbucket, Gerrit and on-prem hosts. | Brief |  |
| Deny-by-default call graph | Peer calls carry the caller's identity and a capped scope, so one hijacked agent cannot take over the mesh. | Research |  |
| Isolation tiers with dispatch refusal | Policy sets the sandbox tier. The broker refuses to send a task to a worker that cannot meet it. | Research | Moved from V1. Becomes a per-worker sandbox profile with a visible confinement badge. Native Windows is unsandboxed, so label it, or use WSL2. |
| Egress proxy and allowlists | Network exits are enforced outside the agent's control, which blocks exfiltration and logs attempts. | Research | Moved from V1. Part of the default sandbox: the allowlist starts empty. |
| Repo trust levels | Untrusted repos lose their own config and hooks and get a stricter sandbox automatically. | Research | Moved from V1. Ask the user to trust a repo before the first run. Stricter defaults for repos with outside contributors. |
| Mutual broker and worker authentication | Both sides prove identity on every connection, with rotation, revocation and protection against a cloned worker identity. | Team |  |
| Metadata-only relay | The broker sees state, timing and exit codes. Transcripts and code stay on the worker and stream live to the browser. | Research | Makes the hosted option easier to trust. End-to-end encryption can follow. |

### Human control

| Feature | Value | Source | Note |
|---|---|---|---|
| Approval inbox with risk tiers | Auto-allow, ask or deny by risk. Cards show the exact command, target host and diff, with an expiry. | Research | Becomes the single attention inbox: blocked, ready for review, failed, worker offline. |
| Pending decisions survive reconnects | Every approval or question has a stable ID in the broker, resolves from the web UI, and is re-sent when a worker reconnects. Long waits suspend and resume the session. | Research |  |

### Cost & gateway

| Feature | Value | Source | Note |
|---|---|---|---|
| Budgets and kill switch | Caps per session, team and day pause or kill runaway agents, including everything in their call chain. | Research | Moved from V1. Start with a hard spend and token cap per task, plus a repeated-step detector. |

### Observability

| Feature | Value | Source | Note |
|---|---|---|---|
| Fleet dashboard | Every worker, its OS, labels, load and health, with sessions grouped by state. | Research |  |

### Platform & admin

| Feature | Value | Source | Note |
|---|---|---|---|
| Single binary, Helm and 15-minute start | Homebrew, winget, MSI, deb, rpm and Helm, with a first agent run inside a quarter hour. | Research |  |

## V1 (30)

Several tasks in parallel with verification, combined review, push notifications and Windows via WSL2.

### Mesh & routing

| Feature | Value | Source | Note |
|---|---|---|---|
| Resource locks and queues | One simulator, one GPU or one flashed board is shared fairly with no double booking. | Research |  |
| Worker health and auto-drain | Unhealthy or sleeping hosts are drained and their tasks rescheduled without a human. | New | Show three states: online, sleeping, offline. Do not cancel work on a missed heartbeat. |
| Auto-configured workers | On start the broker reads CPU, RAM, disk and GPU, then picks a profile, a session slot count and the toolchains to install. | Team | Start with preflight checks (git, agent CLIs signed in, repo reachable) and a profile with a slot cap. |
| Many sessions per worker | One worker is a VM that hosts several agent sessions, such as Claude and Codex threads, each isolated from the others. | Team | Moved from MVP. Start with one worktree per task and a visible cap. Mixed Claude and Codex sessions come next. |
| Windows through WSL2 first | Run Windows workers inside WSL2 so the sandbox works. Mark native Windows workers as unconfined. | Research | Claude Code's sandbox does not run on native Windows. |
| Safe worker updates | Signed, staged updates that drain first, never update mid-job, and keep the previous version for rollback. | Research |  |

### Agent runtime

| Feature | Value | Source | Note |
|---|---|---|---|
| Durable sessions and resume | A session survives a worker reconnect, and another worker can resume it from the stored transcript. | Research |  |
| Artifact store | Screenshots, logs, videos and test reports attach to results, so reviewers see evidence instead of prose. | Research |  |

### Collaboration

| Feature | Value | Source | Note |
|---|---|---|---|
| Cross-agent review gates | A different model on a different host must verify a change before it can merge. | Research | Moved from V2. A clean-context reviewer reads only the diff, the contract and the test output. Cap review rounds at two. |
| Optional agent charter | An agent may start with a mission, abilities and a list of who it may call, or none. This is set per deployment. | Team | Make the task contract mandatory for delegated tasks. The charter stays optional for ad-hoc sessions. |
| Open and closed visibility modes | Choose whether any agent can reach any other agent, or only those an allow-list names. | New |  |
| Decision log per context | Every worker reads one append-only log of decisions, so implicit choices become explicit before they conflict. | Research | Cognition's fix for actions that carry hidden decisions. |

### Git & storage

| Feature | Value | Source | Note |
|---|---|---|---|
| Merge queue and conflict handling | Parallel agent branches merge in order, and a conflict goes back to the right agent instead of a human. | New |  |
| Agent identity and signed commits | Each agent has its own bot identity. Commits carry task and agent trailers and are signed, so branch protection can require them. | New |  |

### Remote access

| Feature | Value | Source | Note |
|---|---|---|---|
| Web terminal without SSH | Open a shell on any worker from the broker's web UI through the worker's existing outbound connection. No sshd, no inbound port. | Team | Off by default per worker. Needs a fresh login and an enrolled device, with short-lived tokens. |
| File browser and port forwarding | Browse worker files and open a worker's local web server in your browser through the same tunnel. | New |  |
| Spectate or take over an agent session | Watch a running agent read-only, or take control of its terminal, then hand it back. | New |  |

### Provider connections

| Feature | Value | Source | Note |
|---|---|---|---|
| API-key mode | A person can run the agent CLIs with an API key through the worker's own configuration instead of a subscription. | Research | Also the route for teams if the product grows that way. |

### Security & governance

| Feature | Value | Source | Note |
|---|---|---|---|
| Hash-chained audit log | Prompts, tool calls, diffs, network calls and approvals are logged tamper-evidently and stream to your SIEM. | Brief | Moved from MVP. Start as a local append-only log on each worker. Hash chaining and export wait for a team that asks. |
| Secrets manifest per machine | The repo lists variable names only. Values live in each machine's keychain and enter a session only on approval. | Research | Never sync secret values through Git or the broker. |

### Human control

| Feature | Value | Source | Note |
|---|---|---|---|
| Mobile triage app | Approve, reject with a comment, pause or stop agents from a phone, even when your laptop is closed. | Research | Start as a web app with push notifications. A native app can wait. |
| Live steer, pause and inject | Redirect a running agent without killing it. | Research | Add fork. All three drivers support some form of interrupt, steer or resume. |
| Combined review of related tasks | Review changes from several tasks that touch coupled code in one screen. | Research | No tool read in the research handles this well. |
| Inline diff comments back to the agent | Comment on a changed line and send it to the agent as a change request. | Research | Claude Code on the web and Orca both do this. |

### Cost & gateway

| Feature | Value | Source | Note |
|---|---|---|---|
| Pre-run cost estimate | See an expected cost range before launching a big fan-out and approve it first. | New | Moved from V2. Evidence shows unpredictable cost is a common complaint. |
| Budget governor | Token and wall-clock caps per task and per chain, a repeated-step detector, and a hard halt. | Research | Repeated steps are the most common failure in multi-agent runs. |
| Cost reporting per task | Show the cost each driver reports for a task. Mark it as an estimate. | Research |  |

### Observability

| Feature | Value | Source | Note |
|---|---|---|---|
| Cross-host trace tree | Follow a task from the first prompt through every peer call and tool call, using OpenTelemetry spans. | Research |  |
| Session replay and timeline | Replay any session step by step, searchable and redacted for export. | Research |  |

### Triggers & automation

| Feature | Value | Source | Note |
|---|---|---|---|
| PR and issue triggered runs | A bug label starts a repro agent on a clean worker, then hands off to a fix agent. | Research |  |

## V2 (24)

Triggers, recipes, richer remote access and a second tier of governance.

### Mesh & routing

| Feature | Value | Source | Note |
|---|---|---|---|
| Custom worker images and lifecycle hooks | Pre-install toolchains and run setup and teardown hooks per session, so every task starts in a known state. | Research | Moved from V1. |
| Transport-ready framing | Design the worker connection so a direct path can be added later without redesign. Log relay versus direct from day one. | Research |  |

### Collaboration

| Feature | Value | Source | Note |
|---|---|---|---|
| Fan-out and fan-in matrix runs | One task runs on mac, windows and linux at once and a coordinator merges the results. | Research | Moved from V1. Defer. Cap parallel writers at 3 to 5 per repo. |

### Git & storage

| Feature | Value | Source | Note |
|---|---|---|---|
| Git and storage ownership manifest | Every path belongs to Git or to storage, never both. The broker generates the rules and both sides reject violations. | Team | Moved from MVP. The MVP uses one static .mesh/ ignore rule instead. The manifest returns if the folder view becomes writable. |
| Ref-scoped push proxy | Rejects pushes outside the task's own branch prefix and blocks force-push to shared branches, whatever the forge allows. | New | Moved from V1. |
| Storage snapshot pinned to a commit | A lock file in Git binds a commit to an immutable storage snapshot, so builds are reproducible. | New | Moved from V1. Replaced for now by putting the artifact manifest hash in the merge-request description. |
| Pre-warmed task inputs | The worker fetches a task's declared inputs into its cache before the agent starts. | New |  |
| Artifact previews and image diffs | Show artifacts on the merge request with thumbnails, size and hash, and side-by-side image diffs. | Research |  |
| Promote an artifact to Git | A person can move a small text artifact into a Git path. It is one-way, so non-overlap stays explicit. | Research |  |

### Remote access

| Feature | Value | Source | Note |
|---|---|---|---|
| Shell approvals and session recording | Interactive shells on production workers need approval and are recorded for audit. | New |  |
| Process manager and fleet actions | List and signal processes, or run a command or push a file to every worker matching a label, with a dry run and per-host results. | New |  |
| Screen share for GUI hosts | See and control a desktop worker in the browser, through the same tunnel. | New |  |
| Saved runbook commands | One-click structured commands with parameters and role checks, for people who should not get a free shell. | New |  |

### Security & governance

| Feature | Value | Source | Note |
|---|---|---|---|
| Capability approval inbox | An admin compares the capabilities a new worker requested with what it attested before approving it. | New | Moved from V1. |
| Clone detection and quarantine | Two live sessions with one worker identity, or sudden label drift, put the worker in quarantine. | New | Moved from V1. |
| Job-scoped credentials | Tokens and cloud credentials expire when the job ends, and revoking a worker can also kill sessions it already holds. | New | Moved from V1. |

### Human control

| Feature | Value | Source | Note |
|---|---|---|---|
| Slack, Teams and webhook alerts | Get pinged on blocked, failed, done or over-budget, with a digest mode against alert fatigue. | Research | Moved from V1. Push notifications from the web app come first. |

### Observability

| Feature | Value | Source | Note |
|---|---|---|---|
| Agent-hours and outcome metrics | Success rate, rework rate and time saved per team, so leaders can see if agents pay off. | New |  |

### Triggers & automation

| Feature | Value | Source | Note |
|---|---|---|---|
| Scheduled and event runs | Nightly matrices, CI failures and alerts start agents on a schedule or an event. | Research |  |
| Recipes library | Shareable task templates declare the capabilities they need, for example “iOS crash repro”. | Research |  |
| Auto-fix CI failures and review comments | When checks fail or a reviewer comments, start a fix task on the same branch. | Research |  |

### Frontier

| Feature | Value | Source | Note |
|---|---|---|---|
| GUI computer-use workers | Windows and macOS workers that drive desktop apps for testing legacy tools with no CLI. | New |  |
| Shared repo memory | Agents write lessons learned to the shared folder, so the next agent starts smarter. | New |  |
| Fleet-wide plan mode | Preview which workers, cost and approvals a task will need before anything runs. | New |  |

## Later (17)

Later, and only when a paying team asks: enterprise controls and ecosystem items.

### Mesh & routing

| Feature | Value | Source | Note |
|---|---|---|---|
| Warm pools and worker snapshots | Prepared workers (deps installed, simulator booted) cut cold start on short tasks. | Research | Moved from V2. Defer. Optimize cold start after the core loop works. |

### Git & storage

| Feature | Value | Source | Note |
|---|---|---|---|
| Storage locks and version checks | Parallel agents writing the same stored file get a clear conflict instead of a silent overwrite. | New | Moved from V1. Probably unnecessary. One task writes its own prefix. Confirm that no workflow needs two agents editing one large file. |
| Embedded Git server for offline sites | An optional built-in forge for air-gapped installs with no external GitHub or GitLab. | New |  |

### Remote access

| Feature | Value | Source | Note |
|---|---|---|---|
| Web IDE with git graph | A browser view of workers, files, diffs and the commit graph. Start with a lightweight Monaco-based shell and a custom git graph, and offer a full VS Code in the browser as an opt-in. Nice to have. | Team | Moved from V2. Ship diff and review first. Competitors ship diff with inline comments, not an IDE. |

### Provider connections

| Feature | Value | Source | Note |
|---|---|---|---|
| Ephemeral credential home per session | A subscription login is placed in a throwaway home directory for one session and removed afterwards. | New | Moved from V1. Cut in practice. The broker must not hold or proxy subscription tokens under Anthropic's published policy. |
| Org-owned and personal connections | Separate company-paid connections from personal ones, with policy on who may use which. Check each provider's terms first. | New | Moved from V1. Shared team logins are not allowed. Use API-key mode for teams. |

### Security & governance

| Feature | Value | Source | Note |
|---|---|---|---|
| Gateway-only LLM keys | Workers never hold a provider key. Each session gets a virtual key with a budget and model allowlist. | Brief | Moved from MVP. Dropped for now. The broker is not a language model, and subscriptions stay on the worker. |
| Session identity tokens | Internal services can verify which agent, task and user a request came from, so existing systems enforce their own rules. | Research | Moved from V1. Defer. Not needed when workers keep their own logins. |
| Policy as code with dry-run | Admins write Cedar or OPA rules and preview their effect on last week's traffic before enforcing. | Research | Moved from V1. Fold into one per-repo, per-worker policy file for now. |
| Prompt and output DLP | Secrets and PII are redacted or blocked before they reach a model provider or a pull request. | Research | Moved from V2. Enterprise item. Defer. |

### Cost & gateway

| Feature | Value | Source | Note |
|---|---|---|---|
| Chargeback and showback | Token spend by team, repo and agent, ready for FinOps. | Research | Moved from V2. Enterprise item. Defer. |
| Provider failover and model allowlist | Route around provider outages and keep teams on approved models. | Research | Moved from V2. Defer. |

### Platform & admin

| Feature | Value | Source | Note |
|---|---|---|---|
| SSO, SCIM and RBAC | Sign in with your IdP, provision from it and scope access per repo and team. | Research | Moved from V1. Defer until a paying team asks. Keep simple roles only. |
| HA broker and upgrade orchestration | Multi-node broker with rolling worker upgrades and no lost sessions. | Research | Moved from V2. Defer. One codebase for hosted and self-hosted first. |
| Air-gapped and FIPS builds | Signed releases, SBOM and an offline updater for regulated networks. | Research | Moved from V2. Defer until an enterprise buyer exists. |

### Frontier

| Feature | Value | Source | Note |
|---|---|---|---|
| Model bake-off harness | Replay the same task across agents and models and compare cost, time and pass rate. | New |  |
| A2A edge gateway | Expose the broker as an A2A server so agents from other organizations can call in under policy. | Research |  |

## Order of risk to retire
1. Agent adapters behave the same: run Claude Code, Codex and OpenCode through one conformance suite. ACP permission handling differs between agents.
2. Outbound-only relay survives corporate proxies and sleeping laptops.
3. Sandbox strength on macOS and Windows workers. Linux is the easy case.
4. Peer calls cannot amplify privilege. Prove it with a red-team repo before any design partner sees it.
5. A poisoned issue title cannot make an agent read ~/.ssh or reach the network. Test the default sandbox with a hostile repo.
6. A task survives a closed laptop lid and resumes with no lost output.
7. The chat agent can reach every worker and delegate, and a delegated task still shows up in a plain task list.
