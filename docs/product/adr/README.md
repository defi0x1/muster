# Architecture Decision Records

One ADR per **Decided** row in the Decisions table of `docs/product/spec/SPEC.md`. Format: Nygard (Status / Context / Decision / Consequences).

ADRs are immutable. To change a decision, change the spec in a PR and add a new ADR that supersedes the old one.

| ADR | Decision | Status |
|---|---|---|
| [ADR-001](001-personal-use-first.md) | Personal use first: one person, one repository, chat-first | Accepted |
| [ADR-002](002-broker-is-plumbing.md) | The broker (the website) is plumbing, not a language model | Accepted |
| [ADR-003](003-communicator-is-hosted-session.md) | The person chats with the communicator, a Claude or Codex session run by the broker | Accepted |
| [ADR-004](004-at-mention-addressing.md) | The person talks to one worker or session by typing @name in chat | Accepted |
| [ADR-005](005-worker-runs-many-sessions.md) | A worker is a machine that can run many sessions | Superseded by ADR-014 |
| [ADR-006](006-vault-and-leases.md) | Sign in once on the website; the broker keeps accounts in an encrypted vault and lends a short lease per task | Accepted |
| [ADR-007](007-github-app-installation-tokens.md) | Connect GitHub as a GitHub App with short-lived installation tokens, one repository | Accepted |
| [ADR-008](008-git-branch-and-pr-per-task.md) | Work comes back through Git: one branch and one pull request per task; agents never push to main | Accepted |
| [ADR-009](009-large-files-outside-git.md) | Large files live in storage that never overlaps Git | Accepted |
| [ADR-010](010-name-communicator.md) | The chat agent is called communicator | Accepted |
| [ADR-011](011-product-name-muster.md) | The product is called Muster | Accepted |
| [ADR-012](012-one-repo-react-spa.md) | Backend and web UI in one repository; the web UI is one React SPA | Accepted |
| [ADR-013](013-macos-first.md) | Build for macOS first | Accepted |
| [ADR-014](014-worker-is-a-process-with-scope.md) | A worker is one muster worker process with a scope | Accepted |
| [ADR-015](015-agent-login-per-worker.md) | Each worker chooses where its agents get their login | Accepted |
| [ADR-016](016-agent-in-a-pty.md) | In a terminal tab the agent runs in a pty the worker owns, and the website mirrors it | Accepted |
| [ADR-017](017-session-tree-and-own-sessions.md) | Sessions form a tree, and typing into a tab is an own session with its own task | Accepted |
| [ADR-018](018-github-sign-in-no-keys.md) | Sign in with GitHub, install the App in the same flow, no SSH or personal keys | Accepted |
| [ADR-019](019-transparent-git-proxy.md) | The Git proxy is a transparent smart-HTTP proxy | Accepted |
| [ADR-020](020-storage-private-and-shared.md) | Storage combines a private area on each worker with a shared layer | Accepted |
| [ADR-021](021-peer-calls-open-by-default.md) | Sessions on the person's own workers can talk to each other by default | Accepted |
| [ADR-022](022-reviewer-and-pr-protocol-configurable.md) | Reviewer identity and pull request protocol are configurable | Accepted |
| [ADR-023](023-worker-context.md) | A worker can own an optional context | Accepted |
| [ADR-024](024-broker-cloud-or-local.md) | The broker runs in the cloud or on the person's computer; local workers are split by folder | Accepted |
| [ADR-025](025-first-build-simple.md) | The first build keeps it simple | Accepted |
| [ADR-026](026-lease-through-broker-proxy.md) | A lease is a per-session bearer for a credential proxy on the broker | Accepted |
| [ADR-027](027-macos-app-tauri-shell.md) | The macOS app is a small Tauri 2 shell around the `muster` binary | Accepted |
