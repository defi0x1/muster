# MVP status: Alpha local (macOS)

State on 2026-11-27, checked against the "First build: Alpha local (macOS)" test script in
`docs/product/spec/SPEC.md`. This file covers what works, what was measured, what is stubbed, and what
only the owner can do.

## Run it (three commands)

Run `muster doctor` first; it checks claude, git, the port and the folders, and prints one fix per problem.

```sh
cargo xtask build                                              # web UI, then target/release/muster
target/release/muster broker --fake-forge ~/path/to/a/test-repo # then open http://127.0.0.1:7777
cd ~/muster-workers/coder && /path/to/target/release/muster worker   # one per terminal tab
```

Needs Rust (stable), pnpm, git, and Claude Code signed in on this Mac. In each tab, confirm the
code shown there on the website. `--fake-forge` keeps pull requests in a local copy of the
repository (merge happens there, nothing reaches GitHub). Real GitHub: `docs/engineering/setup.md`.

These steps were checked from a fresh clone of `main`:
- `pnpm install` and `pnpm build`: 3.5 s.
- `cargo build --release`: 49 s on an M4 Pro.
- The result is one 15 MB binary.

## Mac app (after the MVP)

`cargo xtask app` builds an unsigned `target/app/Muster.app` (25 MB): a Tauri 2 shell in `app/`
with `muster` bundled next to it (ADR-027). The window shows the broker's own website, and the
menu bar has Open Muster, the status (port and workers), Start/Stop and Quit.
- **First launch:** pick the data folder and, optionally, a worker folder. `muster doctor` runs
  first, and its `fix:` lines show in the window.
- **One broker per data folder:** `muster broker` takes `<data>/broker.lock`. A second broker is
  refused with "Muster is already running on <port>". The app reuses a running broker and does not
  stop it on Quit.
- **The broker now also stops cleanly on SIGTERM.** New `/api/health`, with no sign-in and
  counts only.
- **Checked:**
  - The smoke test (`app/tests/smoke.rs`) starts the app, waits for health, quits, and checks that
    the port and lock are released.
  - By hand: the bundled `.app` finds its sidecar, a running broker is reused, and a second broker
    is refused.
- **Not checked:**
  - The first-run window and the menu bar by eye: this terminal has no screen recording
    permission.
  - Starting a worker from the app with real Claude Code. It is checked with fake agents in
    `cargo xtask e2e`.
  - The app in CI: it needs macOS and a window server.
- **Accepted:**
  - If the app is killed instead of quit, its children keep running; the next launch reuses the
    broker.
  - GitHub sign-in happens inside the app window.

## End-to-end run: `cargo xtask e2e`

One command, no manual step, about 2 minutes with the build.
- **Setup.** A fresh run folder in the temp directory. The macOS app (window hidden, its own
  settings file) starts the broker and the worker `app-worker`. Three more workers (`coder`,
  `reviewer`, `tester`) run `muster worker` in a pty each, like terminal tabs.
- **Website.** Playwright drives it in the installed Google Chrome, headless (`web/e2e/`).
  - Before confirming a pairing, it checks that the code on the website is the code in that
    worker's terminal.
  - Every page is checked for console errors and for words outside the spec's Vocabulary.
- **End.** It quits the app with SIGTERM and closes the tabs with SIGHUP. Then nothing whose
  command line names the run folder may still be running.
- **Output.** Screenshots, logs and `results.md` go in the run folder, which is printed and is
  outside the repository.

**What is real and what is fake.**
- **Real:** the app, the broker, the four worker processes and their ptys, pairing, the relay,
  the audit log, the Git proxy, `git push` and the fake forge's merge, and the website.
- **Fake:** the agents (`crates/worker/tests/fake_agent.py`) and the communicator
  (`crates/broker/tests/fake-claude.py`). This makes a run repeatable and costs no quota. Real
  Claude Code was used in runs 1 to 3 below.
- **Not covered:** the app's window and menu bar. Playwright drives the website in Chrome, not
  the app's webview, and this terminal cannot record the screen.

Latest run (2026-11-27, after items 1 to 6 of the post-MVP batch): 26 passed, 0 failed.

| Step | Result | Real or fake | Evidence |
|---|---|---|---|
| 0. Build: web UI, muster, the app | Pass | real | cargo xtask build + app |
| A. The app starts the broker and its worker | Pass | real app (window hidden), real broker | broker on 127.0.0.1:7777, started by the app |
| B. Three terminal tabs run `muster worker` | Pass | real workers in a pty | 3 tabs: coder, reviewer, tester |
| 1. Landing page renders | Pass | real UI | shots/01-landing.png |
| 2. Continue with GitHub, repository chosen | Pass | fake forge (no GitHub) | signed in, repository local/repo; shots/02-home.png |
| 3. Workers pair: confirm the code on the website | Pass | real workers, 3 in a pty + 1 from the app | app-worker, coder, reviewer, tester; codes match the terminal for coder, reviewer, tester; first visible after 0.3 s |
| 4. Workers page: cards and status words | Pass | real UI | shots/04-workers.png |
| 5. Ask the communicator for a feature, a review and a test; approve the plan | Pass | fake communicator (scripted claude -p) | shots/05-plan.png |
| 6. Three workers on their own branches at once | Pass | fake agents | 3 tasks, 3 branches, 3 sessions: muster/t-946873, muster/t-ab0d99, muster/t-ebe95d |
| 7. Approve a permission request | Pass | fake agent asks (PermissionRequest hook) | shots/07-needs-you.png |
| 8. One pull request per task | Pass | fake forge | tester: test-report.txt #3, coder: feature.txt #2, app-worker: app.txt #1 |
| 9. Worker to worker: reviewer reviews coder's work | Pass | fake agents, real relay and audit | 2 peer.say in the audit log; reviewer woke for "Message from coder"; shots/09-graph.png |
| 10. A push to main is refused | Pass | real git push with the coder task's own secret, real Git proxy | git push exit 1; audit: git.push.refused rule git.own-branch |
| 11. Watch a session's live screen and take control | Pass | fake agent in a real pty | typed line reached the agent, control recorded; shots/11-take-control.png |
| 11c. `muster attach` in a terminal: watch, take control, type, detach | Pass | real CLI in a pty (script), fake agent | s-61a4ab: watched, typing refused until control, line reached the agent, take and release audited (logs/attach.tty) |
| 11b. Pause and resume a task | Pass | fake agent, real SIGSTOP/SIGCONT on the worker | t-5e9cd6: task.pause, task.resume; shots/11b-paused.png |
| 12. Merge the pull requests | Pass | fake forge (real git merge) | 3 merged, their 3 sessions ended; shots/12-merged.png |
| 12a. Details tab: rules, branch, pull request, sessions, audit lines | Pass | real UI and audit | t-ab0d99: branch, #2, session s-61a4ab, audit lines shown; shots/12a-details.png |
| 12b. A failed task: Retry starts a new attempt on a new branch | Pass | fake agent fails once | t-a8891d failed, t-a8891d-2 on muster/t-a8891d-2 opened #4; audit new=t-a8891d-2; shots/12b-failed.png |
| 13. Close a tab: the worker shows Offline, nothing hangs | Pass | real worker process | shots/13-offline.png |
| 14. Message an offline worker with @: queued | Pass | real relay | shots/14-queued.png |
| 15. Settings and the audit log render | Pass | real UI | shots/15-audit.png |
| 15b. Command palette: Cmd or Ctrl and K | Pass | real UI | opened the reviewer worker, switched the theme and back; shots/15b-palette.png |
| 16. No console errors on any page | Pass | real UI | none |
| C. Quit the app: broker and its worker stop | Pass | real app | port 7777 closed, app worker gone |
| D. No stray processes | Pass | real | nothing left whose command line names the run folder |

**Retry (item 2).**
- A failed task has **Retry**, and a stopped task has **Start it again** (prototype words).
- The new attempt is a new task with the same goal, plan, worker and owned paths. Its id is
  `<first attempt>-<n>` and its branch `muster/<first attempt>-<n>`.
- The old task keeps its state, and the audit log records `task.retry` with `new=<id>`.
- The e2e run checks it with step 12b: a fake agent fails once, then the retry opens its own
  pull request.

**Pause and resume (item 3).**
- **Controls.** A working task has **Pause** next to Stop, and a paused one has **Resume**
  (prototype). The worker sends SIGSTOP, or SIGCONT, to the agent's process group.
- **Display.** The task shows the banner "You paused this task". Its status reads Asleep ·
  paused by you: the spec allows only six status words, so the detail tells it apart from a
  pause by sleep.
- **Reconnect.** A pause by the person holds when the worker reconnects; only Resume ends it.
  Stopping a paused task sends SIGCONT after SIGTERM, so it ends without the SIGKILL wait.
- **Audit.** `task.pause` and `task.resume` are recorded.
- **Tests.** A worker test checks the agent is really stopped (`ps` state T) and continues. The
  e2e step 11b pauses and resumes a task from the website.
- **Limit.** Only the agent's group is paused. A tool process that left the group (setsid, a
  daemon) keeps running until Stop, which finds it by its session tag.

**Details tab (item 4).**
- **What this task may do:** where it runs, the agent and its login, the owned paths, the branch,
  the pull request, the plan, and the worker context.
- **Check before it can say done:** this build has no check step, and the card says so.
- **Sessions:** each with its state and start time. Timings come from the audit log: first
  activity, pull request opened, merged, last activity.
- **Activity details:** the audit lines about this task. `GET /api/audit?task=<id>` selects them:
  its id, sessions, approvals and branch as targets, `worker/task` actors, and `task=` or `new=`
  details.
- **Tests:** a broker test checks that another task's lines stay out. The e2e step 12a checks
  the tab on a merged task.

Seen while building it, then fixed:
- **A merged task's session stayed live** and showed Working. Merging now ends the task's
  sessions, the same way Stop does. The e2e step 12 checks that no session of a merged task is
  live.
- **"Agent login" showed the worker's setting** ("through the broker"), even while stage 2 was
  off. It now shows the login in effect: the worker's own login until the website has a token to
  lend. The e2e step 12a checks it.

**`muster attach <session>` (item 5).**
- **What it does:** in any terminal on the worker's computer, it shows that session's live
  screen.
- **Keys:** Ctrl-] opens a one-line menu: `d` detaches, and `c` takes control or gives it back.
  Taking control asks to confirm, then typing reaches the agent. The spec left the detach key
  open; Ctrl-] matches the tab, and Ctrl-T would clash with Claude Code.
- **Recording:** taking and giving back control reach the broker as `session.control.take` and
  `session.control.release`, with `from=attach`, and the website shows the session as
  controlled.
- **How it connects:** each worker listens on `~/.muster/attach/<pid>.sock`. The folder is 0700
  and the socket 0600, so only the same user can connect. The socket is removed when the worker
  exits. Watching sends no keys.
- **Tests:**
  - A worker test covers the protocol: an unknown session is refused, keys are ignored until
    control is taken, and closing gives control back.
  - A broker test covers the audit lines.
  - The e2e step 11c runs the real command in a pty, takes control, types a line that reaches
    the agent, and detaches.

**Command palette (item 6).**
- Cmd or Ctrl and K opens it. It holds the prototype's items: go to Home, Workers or Settings,
  ask the communicator, add a worker, switch theme, and open any task or worker. Arrows move,
  Enter runs, Esc closes.
- No new dependency. The matching is a pure function with a unit test, and the e2e step 15b uses
  the real keys.

Found by the run, and fixed:
- **The pairing step waited about 28 s** for `script` to flush its transcript; the tabs now run
  `script -F`.
- **The app ignored SIGTERM.** Killing it (Activity Monitor, `kill`) left the broker and worker
  running. SIGTERM and SIGINT now go through Quit.
- **Short-session title.** The task a message starts was titled "Message from coder/t-…"; it now
  names the worker.
- **The graph said "GitHub" with the fake forge.** It now says "Forge · local", and "the local
  forge" in the line under it, unless the forge is GitHub.
- **A task that owns no files** said "changes only nothing"; it now says "changes no files".

## Live run, step by step

Real Claude Code (the owner's own login, stage 1), three workers in three folders (`coder`,
`reviewer`, `tester`), the fake forge on a small demo repository.

| Step | Result | Notes |
|---|---|---|
| 1. Run the broker | Pass | Binds 127.0.0.1:7777 only. |
| 2. Continue with GitHub, choose a repository | Pass (fake forge) | With the fake forge, sign-in is local and the repository is the `--fake-forge` repo. The GitHub flow is built but untested (see below). |
| 3. `muster worker` in each tab, confirm the code | Pass | The worker connects 2 ms after start and the pairing shows on the website within seconds, well inside the 2-minute line. Three codes confirmed; all three workers show on the graph. |
| 4. Set a role per worker | Pass (third run) | Role `reviewer` plus a context text set on the worker page. The communicator, asked only for a feature "as their roles suggest", gave the code to coder and the review to reviewer. |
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

## Third run: roles, and reviewer reviewing on its own

Run on the build with every review fix in place. Two workers took part: coder (no role) and reviewer (role `reviewer`, with a context).
- **Plan from roles:** the request was only "add divide() … use my workers as their roles suggest". The communicator planned coder's task and said reviewer would review once the pull request was open.
- **First review attempt failed:** reviewer's first session exited at the folder-trust dialog. The worker sent Down and Enter before the dialog took input, so Enter chose "No, exit"; coder had only been lucky. **Fixed in d7cc79f:** the worker now presses Enter only once the screen shows "Yes" selected, and has a unit test plus a fake that redraws the marker.
- **Second review attempt passed:** after the fix, reviewer checked out `origin/muster/<coder task>` and ran the tests on coder's code. It wrote `REVIEW.md` (pull request #2) and sent coder its verdict ("APPROVE" with two nits) through the `send` tool. Coder then applied the nits by itself.
- **Gap, fixed after run 3:** a message to a worker that is online but has no session used to wait in the queue, so the communicator's first "please review" stayed queued. Now such a message starts a short task on that worker ("Message from …", no owned paths, so it can read and reply but not change files), and the message is delivered when the session starts. Messages to an offline worker still wait. Test: `message_to_an_idle_online_worker_starts_a_short_session`. Not yet tried in a live run.

## Security review (four reviewers who did not write the code)

Each reviewer tried to break one part and wrote a failing test for every real finding. All findings below are fixed, and their tests now pass and run in CI.

| Part | Findings fixed |
|---|---|
| git-proxy (4) | A zero-padded tree mode (`040000`) hid a workflow change. An extra `parent` header after `committer` let a force push through. A 710-byte tree bomb stalled inspection. A delta bomb expanded before the size check. Fixes: canonical modes only, parsing headers the way git does, walking each tree once with a cap and a 30 s deadline, and a pre-scan of declared object sizes. |
| broker auth (5) | A worker could revive a stopped task. A worker could shadow another task's id to steal its messages. There was no Host header check (DNS rebinding could complete GitHub App setup). OwnedPaths widened planned tasks. Cutting the audit tail went undetected. Fixes: ended tasks are final, exact ids are resolved first, names are checked and ids validated, a Host check (421) and the cookie on `/setup`, own-session-only owned paths, and the audit head is stored in the DB. |
| worker (7) | Prefix git allow rules gave arbitrary reads, writes and code execution (`git diff --no-index`, `--output`). The bare `Read` allow read anywhere. A peer message typed into an open permission dialog approved it. The hook socket had no authentication. The secret URL was in the reflog and argv. Transcript substrings cancelled approvals. Double-forked children survived a stop. Fixes: exact allow rules only, `blockReads/WritesOutsideWorkingDirectories`, deny rules for dangerous git options, messages held while an approval is open, a per-session socket token, the URL passed through env config with no reflog, parsed transcript lines, and an env-tag kill. |
| communicator (8) | Tool errors reached the model unwrapped. Path overlap was bypassed with `./` and `..`. Sessions could flood billable turns. The prompt write had no deadline. A worker name could shadow another worker's id. Plans could own paths outside the repo. The bearer token worked on `/api/say`. Invalid UTF-8 killed the MCP server. All fixed. |

Not confirmed or not fixed (kept as known limits):
- Unlimited pending pairings and unbounded offline message queues (local threat only).
- The browser cookie never expires and there is no sign-out.
- Claude Code's built-in read-only commands still run without asking unless a rule names them.
- Own-session ids are validated, not assigned by the broker.
- The deny-rule gap for worktrees created later is closed by `blockReadsOutsideWorkingDirectories`; reads outside the worktree are refused, not prompted.

## Spike results

| Spike | Verdict | Numbers |
|---|---|---|
| SP-2: agent in a pty | Pass | Hook events arrive 13 to 18 ms after a tool call. The transcript is 76 ms to 4.4 s late, so it is only a backup. Approvals can be answered from the tab or the website. `--setting-sources "" --strict-mcp-config` blocks repository hooks, env, `.mcp.json` and `apiKeyHelper`. |
| SP-1: lending a login | Pass | A loopback credential proxy adds no measurable latency: median 281 ms against 284 ms direct. Revoking with 403 ends a session in 0.64 s; with 401 it takes 184 s. Two sessions on one login worked. |
| SP-6: GitHub and the Git proxy | Partial | The local half passes: the full ref-policy list, no-thin packs, and a fuzz run of 3.3 M inputs. A 50 MB push costs +1.2 s through the proxy. The spike measured 0.21 s, but its upstream buffered, which made the direct baseline slower. The GitHub half needs the owner's App. |

## Decisions taken during the build

All of these were decided by the spec session for the owner, and are recorded in the spec and ADR-013 to ADR-027.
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

- **Lending a login from the broker (stage 2)** is built: the vault, the credential proxy at `/lease/anthropic/*` with 403 on revoke, and the worker lease env. It is tested only against a fake upstream. It is off until the owner pastes a `claude setup-token` token in Settings > Connections; until then every session uses the Mac's own login.
- **Codex.** Not installed on this Mac, so it is untested. Only the Claude driver exists.
- **Out for now (spec):** QUIC and the TCP 443 fallback, Linux and Windows, the shared storage layer, sandbox hardening, several people, a cloud broker, a web IDE, passkeys.
- **Mac app.** Signing, notarization, auto-start at login, auto-update, and Windows and Linux apps are not built. More than one worker from the app is not built either; run more with `muster worker` in a terminal.
- **Website.** The Files task tab is not built (no storage layer yet).
- **Steps and sessions are kept in memory**, so a broker restart signs the person out. Tasks, plans, approvals and the audit log are on disk.

## Known limits (accepted)

- **Dependabot alert #2 (`glib`, `app/Cargo.lock`).** It is in Tauri 2's Linux GTK code, which is
  never built on macOS, and Tauri 2 pins that version. The owner can dismiss it as not used.

- **Deny rules cannot carve out an exception** (deny beats allow): the worker denies its key, log, clone, session files and the other worktrees that exist when a session starts. Worktrees created later are not covered.
- **Folder isolation only.** Workers on one computer run as the same user. A session can try to read other folders; the deny rules and approvals stop it, but there is no OS sandbox. In the live run a reviewer tried to list other workers' folders and was denied. Do not test on a repository that holds secrets.
- **Codex** is untested.
- **The GitHub half is untested** until the owner creates the App: App creation by manifest, sign-in with install, the installation token without workflows, `DELETE /installation/token`, and opening pull requests on github.com. It was tested only against a local fake GitHub.
- Many Claude sessions at once use up the plan quota. Start with three workers.

## Only the owner can do

1. Create the GitHub App: open `http://127.0.0.1:7777/setup/github`, one click (`docs/engineering/setup.md`).
2. Install it on one throwaway private repository while signing in, then run the four checks in `docs/engineering/setup.md`.
3. Optional: run `claude setup-token` and paste the token in Settings > Connections, so the broker lends the login (stage 2). Then run one short task to confirm it works against the real API.
4. Merge the pull requests: Muster never merges into `main` by itself.
