# Team notes

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

A living log of what the team has decided and what is still open. The design is in progress, so entries here change. Last updated 2026-11-25.

> **Superseded in part (2026-11-27).** The build specification now lives in the Spec tab of the Muster prototype: https://claude.ai/artifact/ARrjNPHiq8nMpgBmyJFVk4. Where this page disagrees, the Spec wins. Changes since these notes: the product is called Muster; the chat agent is the communicator, not Concierge; the word is worker, not machine; navigation is Home, Workers, Settings; sign-in is with GitHub; storage combines a private area per worker with a shared layer; workers can talk to each other by default; the first build is macOS only. The records below are kept as written.

### Shape of the product (confirmed by the team)

The broker is a web app. A person signs in from a browser, talks to Claude or Codex there, and sees every worker. The workers are that person's own machines, such as a home desktop and an office laptop, all working on the same Git repository. The person signs in to GitHub, Claude and Codex once on the website. The broker keeps those accounts in an encrypted vault and lends a short-lived session to a machine only while a task runs, so a worker needs no login of its own. This is a personal product first: one person, one repository, and a chat with an agent as the main way to work. The broker is plain infrastructure and is not a language model. The earlier enterprise-first framing in the brief no longer applies. See it working in the [clickable prototype].

### Decisions since the second research round
- **First audience:** one person, personal use.
- **Main interaction:** chat with an agent.
- **Scope:** one repository and one user.
- **The broker is not a language model.** It routes, queues and relays. The chat agent runs as a session on a worker.
- **Provider terms:** the team has its own information and confirms the design stays within policy. This page does not record that evidence.
- **Open, with recommendations on the Design options tab:** whether the broker may see content, and which ACP to use.

### The prototype assumes this. Please confirm or correct each item.

These are proposals shown as product behavior. They are not team decisions until you confirm them.
- **Git host:** GitHub only. The team said merge request, which is GitLab's word. GitLab and other hosts are not shown.
- **Sessions:** one task has one session. The chat agent is a session tied to one machine.
- **Onboarding order:** passkey account, then the first machine, then exactly one repository through a GitHub App limited to mesh/* branches. The first machine hosts the chat agent automatically. The order is a proposal.
- **Navigation:** five places: Home (what needs you, what is running, live map), Concierge (chat), Tasks (with Git history and Files), Machines, Settings. Diagrams, the activity log and the two-sided layout live under Settings, Advanced.
- **Words:** "pull request" instead of the team's "merge request" (GitHub only), "machine" instead of worker, "task" instead of session. Every state shows an icon and a word, from six: Needs you, Failed, Working, Ready, Asleep, Offline.
- **Choosing the machine:** the chat agent picks the machine for each task and says why. You can override it. This is not decided.
- **Asleep:** a sleeping machine pauses its tasks and they resume when it wakes. It is not shown as a failure. Whether to pause or fail is open.
- **Worker app:** a local screen (menu bar on macOS, tray on Windows, a service plus a command on Linux) and a command line. Someone at the machine can turn on the remote terminal without a passkey. From the broker it needs a passkey.
- **Routing:** workers ask the chat agent first. It answers from AGENTS.md without asking you. Installing a dependency needs your approval.
- **Removing a machine:** blocked while it has tasks. It revokes the certificate right away.
- **Chat:** you chat with the Concierge, a communicator worker, not with the website. It runs on one of your machines or on a built-in worker next to the website, and talks to the sessions on the other workers. The website only relays, keeps the vault, and checks policy.
- **Accounts:** the person signs in to GitHub, Claude and Codex once on the website. The broker keeps them in an encrypted vault and lends a short lease to a machine per task. A machine stores no login. How a machine uses a lease (a short-lived credential or a proxy) needs a technical spike.
- **Labels and policy:** each machine has capability labels (OS, tools, zone) and tasks say what they need. Agent calls between machines are checked by policy (read-only by default).
- **Chat agent while its machine sleeps:** the history cannot be read, and you can start a new chat on another machine.
- **Windows:** the prototype offers WSL2 (sandboxed, recommended) and native (unconfined). Which one is the default is OPEN, because the research disagreed.

Not reconciled yet: the Features tab still lists 38 MVP items, far more than the prototype shows.

### Requirements from the team discussion

| # | Requirement | Priority | Where it lands |
|---|---|---|---|
| 1 | Git management. Workers run in parallel and communicate through merge requests. | Must have | Git & storage |
| 2 | A storage layer for large files, like a shared folder. Git and storage never overlap, because overlap breaks file versioning. | Must have | Git & storage |
| 3 | Any agent can talk to any other agent. At start an agent may carry a mission, or not, depending on setup. | Core | Collaboration |
| 4 | Remote control without SSH, for example reaching a worker from the web UI through the broker. Open to extending the idea. | Core | Remote access |
| 5 | Onboard a worker like a GitHub runner, with strict mutual authentication between broker and worker. | Security critical | Mesh & routing, Security |
| 6 | A web IDE like VS Code to view workers and git, with a git graph. | Nice to have | Remote access |
| 7 | When a worker starts, the broker sets it up to fit the machine's resources and the task. | Core | Mesh & routing |
| 8 | A communicator worker the human talks to, which talks down to the other workers. Not to be called an orchestrator. | Core | Collaboration |
| 9 | Users can connect subscriptions from several providers (Claude Code and others), not just one. | Core | Provider connections |
| 10 | A worker is essentially a VM. One worker can host many sessions: subagents or threads of Claude, Codex and others. | Core | Mesh & routing |
| 11 | The broker is a web app that connects to Codex or Claude. Workers are the user's own local machines (home, office) working on one shared Git repository. | Core | Whole product |

### Proposed design decisions
- **One owner per path.** Each workspace has a Git root and a storage root. The broker writes an ownership manifest, and both Git and storage reject writes outside their own paths.
- **Link by ID, never by copy.** Markdown and merge requests refer to a stored file by its content ID, so a file's history lives in exactly one system.
- **Two channels between agents.** Peer calls for quick questions. Merge requests for work that needs a record and a review.
- **Remote shell over the existing tunnel.** The worker only dials out, and the broker multiplexes terminal, files and ports on that connection.
- **A worker has slots.** Capacity comes from measured CPU and RAM, and each session gets its own home, worktree, ports and limits.
- **Provider logins stay on the worker.** The worker runs the user's own logged-in Claude Code and Codex. The broker keeps the sessions and the GitHub App key in an encrypted vault and lends them per task. API-key mode is the path for teams.
- **Git through external forges first.** The broker holds the GitHub App key or GitLab credential and mints a token per task. A forge-side merge queue sequences merges.
- **Enrollment like a runner.** One-time token, a key pair made on the worker, a short-lived mutual-TLS certificate, and admin-assigned labels as the trust boundary.
- **Web access in two steps.** A light Monaco-based shell first, a full VS Code in the browser as an opt-in later.

### Open questions for the team
1. External Git hosts only, or also an embedded server for offline sites? Research leans to external hosts first.
2. Is storage per project or global, and what is the retention rule?
3. Can agents see each other by default (open) or only when allowed (closed)?
4. May a personal subscription be used by teammates? No. Anthropic's terms bar sharing credentials. Each person signs in on their own machines, and teams can use API-key mode.
5. Which “ACP” to use is not chosen yet. Recommendation: native drivers for Claude and Codex first, Zed's Agent Client Protocol as the adapter for other agents, and A2A ideas for anything external. IBM's protocol is now part of A2A, so skip it.
6. What should the communicator be called? Research suggests Concierge or Liaison. Avoid Conductor, Commander and Coordinator, which carry the orchestrator meaning again.
7. Who hosts the broker: a service you run for users, or something each user hosts themselves, for example on a home server or a small VPS?
8. Answered: the broker is not a language model. It keeps accounts in an encrypted vault. The chat agent runs as a session on a worker.
9. Answered: one person with several machines.

### Research findings

| Track | Finding | Confidence |
|---|---|---|
| Storage layer | Git LFS and git-annex keep a pointer in Git for the same path, which breaks the no-overlap rule. The best base is an S3-compatible content-addressed store with a manifest owned by the broker. One ownership file generates the .gitignore rules and the hooks. Git may hold only a lock file of path, hash and size. Agents use tool calls first, and a mounted folder is optional because macOS mounts are fragile. | Medium JuiceFS and git-annex pages read. lakeFS, Xet and DVC from background knowledge. |
| Git and merge requests | Integrate external forges first and do not embed a Git server. One branch and one worktree per task, and agents never push to the default branch. The forge's merge queue or train sequences the merges. GitHub App installation tokens last one hour and can be scoped to repositories. GitLab project tokens are coarser, so the real boundary is protected branches. Chatty agents hit GitHub's secondary rate limits, so route all writes through the broker. Worktrees stop file collisions but not integration conflicts or shared ports and databases. | Medium GitHub and GitLab docs read. Gerrit and Bitbucket not verified. |
| Remote access and web IDE | Multiplex terminal, file and port channels over the worker's outbound connection, with no SSH server. Start with a lightweight Monaco-based web shell (worker list, file tree, diff, terminal) and offer code-server as an opt-in. Microsoft's Marketplace terms exclude forks, so use Open VSX. Write your own git graph, because gitgraph.js is archived. Prefer structured command runners over free shells for restricted roles, since deny lists on a shell can be bypassed. | Medium-low Teleport and licensing pages read. Tunnel details from background knowledge. |
| Onboarding and authentication | GitHub's registration token lasts one hour and JIT runners take a single job. Use a one-time enrollment token, a key pair made by the worker, attestation where available and a short-lived mTLS certificate. Treat self-reported labels as hints and admin-assigned labels as the trust boundary. Anthropic's consumer terms bar sharing login credentials and non-API automated access unless explicitly permitted, so allow subscriptions per user on that user's own workers only. OpenAI's Codex docs say to use API keys for CI. | Medium GitHub, GitLab, Buildkite, Teleport, Tailscale and provider pages read. TPM and cgroup details from background knowledge. |

### Worker onboarding flow (proposed)
1. An admin creates a worker slot with a runner group, a profile and an expected OS. The broker returns a one-time enrollment token that lasts at most an hour.
2. On the host, a signed installer registers with that token. It carries the broker's pinned certificate authority.
3. The worker makes its own key pair, in a TPM or Secure Enclave where available, and sends the public key, the token and any attestation.
4. The broker marks the token used. For sensitive profiles the worker waits until an admin approves it.
5. The broker issues a short-lived client certificate and pushes the worker's configuration: slots, agents, toolchains and sandbox tier.
6. The worker connects out over mutual TLS and renews before the certificate expires.

### Merge-request protocol (proposed)

States as labels: claimed, working, ready for review, changes requested, blocked, queued, merged, abandoned. Agents propose a state and the broker applies it, so the state machine stays auditable.
- **Author agent:** opens a draft MR with a handoff block in the description (task, dependencies, files touched, open questions, next actor).
- **Reviewer agent:** a separate identity that posts a review or a status check.
- **Humans:** keep final approval and merge, or delegate through policy.
- **Broker:** reads forge webhooks and fans them out, so workers never poll the forge.

### Git and storage ownership (proposed)

One file in Git is the source of truth. A generator turns it into .gitignore rules, a pre-commit hook, a server-side push check and a broker check on storage writes. Git may reference a stored file only through a Git-owned lock file listing path, hash and size.

```
git:      src/**   docs/**   *.md
storage:  assets/**   data/**   artifacts/**
rules:    no path matches both · longest prefix wins · nested ownership is banned
change:   moving a path between owners is a migration task, never an in-place edit
```
