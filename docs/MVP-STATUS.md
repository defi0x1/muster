# MVP status: Alpha local (macOS)

State on 2026-11-27, checked against the "First build: Alpha local (macOS)" test script in
`docs/spec/SPEC.md`. This file covers what works, what was measured, what is stubbed, and what
only the owner can do.

## Run it (three commands)

```sh
cargo xtask build                                              # web UI, then target/release/muster
target/release/muster broker --fake-forge ~/path/to/a/test-repo # then open http://127.0.0.1:7777
cd ~/muster-workers/coder && /path/to/target/release/muster worker   # one per terminal tab
```

Needs Rust (stable), pnpm, git, and Claude Code signed in on this Mac. In each tab, confirm the
code shown there on the website. `--fake-forge` keeps pull requests in a local copy of the
repository (merge happens there, nothing reaches GitHub). Real GitHub: `docs/SETUP.md`.

These steps were checked from a fresh clone of `main`:
- `pnpm install` and `pnpm build`: 3.5 s.
- `cargo build --release`: 49 s on an M4 Pro.
- The result is one 15 MB binary.

## Live run, step by step

Real Claude Code (the owner's own login, stage 1), three workers in three folders (`coder`,
`reviewer`, `tester`), the fake forge on a small demo repository.

| Step | Result | Notes |
|---|---|---|
| 1. Run the broker | Pass | Binds 127.0.0.1:7777 only. |
| 2. Continue with GitHub, choose a repository | Pass (fake forge) | With the fake forge, sign-in is local and the repository is the `--fake-forge` repo. The GitHub flow is built but untested (see below). |
| 3. `muster worker` in each tab, confirm the code | Pass | The worker connects 2 ms after start and the pairing shows on the website within seconds, well inside the 2-minute line. Three codes confirmed; all three workers show on the graph. |
| 4. Set a role per worker | Not run | The settings exist (role, context, agent login); not exercised in this run. |
| 5. Ask for a feature, a review and a test run; approve the plan | Pass | The communicator proposed the feature first and said the review and test run would follow once the pull request existed. Approve to pull request #1 Ready: 103 s, including 3 website approvals. Review and test then ran in parallel on reviewer and tester (pull requests #2 and #3). |
| 6. Watch the graph, worker messages, a live session screen | Pass | The graph shows workers and their sessions live. Screen mirrors the real Claude TUI. Steps show every tool call. reviewer sent coder a message with the `send` tool; it appeared in the chat, in the audit log (`peer.say`), and inside coder's terminal as `[message from reviewer/t-…]`. tester reported to the communicator the same way. |
| 7. Approve a permission request | Pass | 15 asked, 10 approved and 5 denied, all from the website. The tab and the website stay in sync (first answer wins). |
| 8. Merge the pull requests | Pass | Merge on the website merges into `main` of the fake forge repository. |
| 9a. Close a tab | Pass | The worker shows Offline, its agent processes are gone, nothing hangs. |
| 9b. Message a worker with @ | Pass | `@coder` while offline: "Queued. Delivered when coder wakes." |
| 9c. Push to main | Pass (refused) | A real fast-forward push to `main` through the Git proxy with a live task secret was refused with our reason shown by git. `main` was unchanged, and the audit log has `git.push.refused`, rule `git.own-branch`. A push to another task's branch was refused the same way. |

Pass criteria:
- First worker visible within 2 minutes: **pass**, seconds.
- Three workers busy at once without touching each other's branches: **pass**. Each task has its own `muster/<task>` branch and the proxy refuses any other ref.
- Real worker to worker messages on the graph and in the audit log: **pass**.
- One pull request per task: **pass**, 3 tasks and 3 pull requests.
- A push to main is refused: **pass**.
- Closing a tab shows the worker offline and nothing hangs: **pass**.

## Found in the live run, and fixed

| Problem | Fix |
|---|---|
| A session could not read other tasks' branches, so reviewer and tester could not see coder's change. | Each session fetches `refs/heads/*` into `origin/*` through the proxy when it starts and when a message arrives. |
| Agents did not know Muster pushes and opens the pull request, so they tried `gh` and `git remote`. | A short fixed preamble on every session prompt. |
| Session commits carried a Claude `Co-Authored-By` trailer. | Attribution is off in the settings file we write. Worker commits use the owner's git identity. |
| `HOME` is shared, so `gh` could use the owner's GitHub login. | Empty `GH_CONFIG_DIR` per session, and deny rules for `gh`, `git push`, `git remote` and `git config`. A per-session `HOME` was tried and breaks the computer's own Claude login ("Not logged in"), so `HOME` stays shared. |
| A merged task turned "stopped" when its tab closed. | Final statuses are not overwritten. |
| The communicator was not told when a task became Ready, Failed or Merged. | One `<worker-output>` note turn, coalesced within 2 s. Ready and Failed notes are never dropped. |
| A stale pending pairing stayed listed after its worker left. | Removed on disconnect. |
| Too many permission prompts: 15 for three small tasks. | `acceptEdits` plus a narrow allowlist (read-only git and Claude's Read, Glob and Grep tools) and explicit deny rules. The approval count per task is now in the audit log, for tuning. |
| `jsonwebtoken` 9.3 advisory (Dependabot). | The GitHub App JWT is signed directly with `ring`; `jsonwebtoken` is gone. |

## Re-check after the fixes

A second short live run from the fresh clone, built with `cargo xtask build`. It used two workers
(`coder`, `tester`) and asked for a feature on coder plus a test run of coder's branch on tester.
- **Plan to pull request:** 53 s, with 2 approvals. The first run took 103 s and 3 approvals.
- **Branch reading works:** tester checked out `origin/muster/<coder task>` and tested coder's commit `7debf63`, as `TEST-RESULT.md` records.
- **No unprompted step:** the communicator proposed the tester step by itself once the pull request opened.
- **Clean commits:** they carry the owner's git identity and no trailer.
- **Approval counts in the audit log:** coder asked 2 times and tester 4 times. That is fewer prompts than before. Bash used to write files or run Python still asks, as decided.

## Spike results

| Spike | Verdict | Numbers |
|---|---|---|
| SP-2: agent in a pty | Pass | Hook events arrive 13 to 18 ms after a tool call. The transcript is 76 ms to 4.4 s late, so it is only a backup. Approvals can be answered from the tab or the website. `--setting-sources "" --strict-mcp-config` blocks repository hooks, env, `.mcp.json` and `apiKeyHelper`. |
| SP-1: lending a login | Pass | A loopback credential proxy adds no measurable latency: median 281 ms against 284 ms direct. Revoking with 403 ends a session in 0.64 s; with 401 it takes 184 s. Two sessions on one login worked. |
| SP-6: GitHub and the Git proxy | Partial | The local half passes: the full ref-policy list, no-thin packs, and a fuzz run of 3.3 M inputs. A 50 MB push costs +1.2 s through the proxy. The spike measured 0.21 s, but its upstream buffered, which made the direct baseline slower. The GitHub half needs the owner's App. |

## Decisions taken during the build

All of these were decided by agentics-70 for the owner, and are recorded in the spec and ADR-013 to ADR-026.
- **Transport.** WebSocket over localhost, no QUIC or mTLS yet.
- **Pairing.** ed25519 key per worker folder, a confirmed code, and a signed challenge on every connection.
- **Leases.** A credential proxy on the broker by default, an env token as the fallback, or the worker's own login (ADR-026). The first build uses the own login.
- **Communicator.** `claude -p` per turn, hosted by the broker, with no built-in tools and only Muster's MCP tools.
- **Git.**
  - The proxy is a transparent smart-HTTP proxy and always advertises no-thin.
  - Workflow changes are guarded by a token without the `workflows` permission.
  - Known gaps: removing the whole `.github/workflows` folder, and re-pointing a path at an object the server already has.
- **Permissions.** `acceptEdits`, a narrow allowlist, deny rules, and the approval count per task in the audit log.
- **Workspace.** 5 crates (proto, broker, git-proxy, worker, muster) plus xtask and `web/`.

## Stubbed or not in this build

- **Lending a login from the broker (stage 2).** The design is settled (ADR-026), but the credential proxy on the broker is not built. Every session uses the login already on the Mac.
- **Codex.** Not installed on this Mac, so it is untested. Only the Claude driver exists.
- **Out for now (spec):** QUIC and the TCP 443 fallback, Linux and Windows, the shared storage layer, sandbox hardening, several people, a cloud broker, a web IDE, passkeys.
- **`muster attach <session>`.** Not built. The tab shows its sessions; switch between them with Ctrl-].
- **Website.** The command palette, pause and resume, and retry are not built. The Files and Details task tabs are not built either.
- **Steps and sessions are kept in memory**, so a broker restart signs the person out. Tasks, plans, approvals and the audit log are on disk.

## Known limits (accepted)

- **Deny rules cannot carve out an exception** (deny beats allow): the worker denies its key, log, clone, session files and the other worktrees that exist when a session starts. Worktrees created later are not covered.
- **Folder isolation only.** Workers on one computer run as the same user. A session can try to read other folders; the deny rules and approvals stop it, but there is no OS sandbox. In the live run a reviewer tried to list other workers' folders and was denied. Do not test on a repository that holds secrets.
- **Codex** is untested.
- **The GitHub half is untested** until the owner creates the App: App creation by manifest, sign-in with install, the installation token without workflows, `DELETE /installation/token`, and opening pull requests on github.com. It was tested only against a local fake GitHub.
- Many Claude sessions at once use up the plan quota. Start with three workers.

## Only the owner can do

1. Create the GitHub App: open `http://127.0.0.1:7777/setup/github`, one click (`docs/SETUP.md`).
2. Install it on one throwaway private repository while signing in, then run the four checks in `docs/SETUP.md`.
3. For the broker to lend a login later: run `claude setup-token` once (stage 2, not built yet).
4. Merge the pull requests: Muster never merges into `main` by itself.
