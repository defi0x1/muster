# Architecture Decision Records

One ADR per **Decided** row in the Decisions table of `docs/spec/SPEC.md`. Format: Nygard (Status / Context / Decision / Consequences).

ADRs are immutable. To change a decision, change the spec in a PR and add a new ADR that supersedes the old one.

| ADR | Decision | Status |
|---|---|---|
| [ADR-001](001-personal-use-first.md) | Personal use first: one person, one repository, chat-first | Accepted |
| [ADR-002](002-broker-is-plumbing.md) | The broker (the website) is plumbing, not a language model | Accepted |
| [ADR-003](003-communicator-is-hosted-session.md) | The person chats with the communicator, a Claude or Codex session run by the broker | Accepted |
| [ADR-004](004-at-mention-addressing.md) | The person talks to one worker or session by typing @name in chat | Accepted |
| [ADR-005](005-worker-runs-many-sessions.md) | A worker is a machine that can run many sessions | Accepted |
| [ADR-006](006-vault-and-leases.md) | Sign in once on the website; the broker keeps accounts in an encrypted vault and lends a short lease per task | Accepted |
| [ADR-007](007-github-app-installation-tokens.md) | Connect GitHub as a GitHub App with short-lived installation tokens, one repository | Accepted |
| [ADR-008](008-git-branch-and-pr-per-task.md) | Work comes back through Git: one branch and one pull request per task; agents never push to main | Accepted |
| [ADR-009](009-large-files-outside-git.md) | Large files live in storage that never overlaps Git | Accepted |
| [ADR-010](010-name-communicator.md) | The chat agent is called communicator | Accepted |
| [ADR-011](011-product-name-muster.md) | The product is called Muster | Accepted |
| [ADR-012](012-one-repo-react-spa.md) | Backend and web UI in one repository; the web UI is one React SPA | Accepted |
