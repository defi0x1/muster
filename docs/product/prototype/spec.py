import re, html as _h

_js = open("proto2/proto3.js", encoding="utf-8").read()
_rows = re.findall(r'\["(Website|Worker app)","([SW]-\d\d)","([^"]+)","([^"]+)"', _js)

def esc(t):
    return _h.escape(t, quote=False)

def pill(txt, cls="neutral"):
    return '<span class="pill %s">%s</span>' % (cls, esc(txt))

def tbl(head, rows, raw=False):
    th = "".join("<th>%s</th>" % esc(h) for h in head)
    body = ""
    for r in rows:
        body += "<tr>" + "".join("<td>%s</td>" % (c if raw else esc(c)) for c in r) + "</tr>"
    return '<div class="tablewrap"><table><thead><tr>%s</tr></thead><tbody>%s</tbody></table></div>' % (th, body)

def ul(items):
    return '<ul class="muted" style="padding-left:18px;margin:6px 0 0;display:flex;flex-direction:column;gap:4px">' + "".join("<li>%s</li>" % i for i in items) + "</ul>"

def card(title, inner, note=None):
    n = '<p class="muted" style="font-size:13px;margin:4px 0 8px">%s</p>' % note if note else ""
    return '<div class="card"><h3>%s</h3>%s%s</div>\n' % (title, n, inner)

# ---------- decisions ----------
_cls = {"Decided": "good", "Recommended": "warn", "Open": "bad"}
def dr(t, st, why):
    return [esc(t), pill(st, _cls[st]), esc(why)]

decisions = [
    dr("Personal use first: one person, one repository, chat is the main way to work", "Decided", "From the team. The enterprise-first framing in the original brief no longer applies."),
    dr("The broker (the website) is plumbing, not a language model", "Decided", "It relays, keeps the vault, checks policy and records the audit log."),
    dr("The person chats with the communicator, a Claude or Codex session run by the broker", "Decided", "It is part of the broker side: an agent session on the built-in worker next to the website. The broker itself stays plumbing. The communicator talks to the sessions on the person's workers through the broker."),
    dr("The person talks to one worker or one session by typing @name in the chat", "Decided", "The communicator relays the message. See flow F-4."),
    dr("Build for macOS first. Linux and Windows come after macOS works end to end", "Decided", "The owner chose this on 2026-11-27. The first build covers the Seatbelt sandbox, launchd service, menu bar app and the macOS install command only. Windows work (WSL2 or native, token and WFP sandbox, Windows service, tray, signing) is the largest part of the sandbox and is deferred, as is Linux. Keep the platform-specific code behind traits so the other systems can be added without changes to the core. The Windows examples in the prototype stay as design."),
    dr("Each worker chooses where its agents get their login: from the broker (default) or from the agent already signed in on that worker", "Decided", "The owner chose this on 2026-11-27. Many workers have no Claude or Codex installed or signed in, so the broker login is the default. A worker that already has its own login can use it. This makes SP-1 (how the broker lends a login to a worker) a blocker for the first build,. The owner has a plan for the provider terms and will add them if the product works (2026-11-27), so the spec does not track them. The project is called an MVP for now."),
    dr("A worker is one muster worker process with a scope: a whole computer (a service) or one folder (a terminal tab). It runs many sessions, Claude and Codex mixed", "Decided", "A worker needs no login of its own. The product says worker, never machine. A computer can be one worker, or run several, for example one terminal tab per folder (owner, 2026-11-27). Each session has its own agent, worktree and pty, whatever the scope. The communicator picks the agent per task. Open: for a computer-wide worker no tab exists, so the person attaches from a terminal with muster attach <session> or watches on the website."),
    dr("Sessions form a tree, like Claude Code: the communicator is the main session, worker sessions sit under it, and the person can open any session and chat with it directly", "Decided", "The owner approved this on 2026-11-27. For the first build the tree has two levels: communicator and worker sessions. A subagent that an agent starts inside its own session shows only if the agent exposes structured events (SP-2); until then it appears only in the terminal screen of its parent. Rules: what the person types directly to a session (or at least the outcome) is reported up to the communicator so it does not hand out conflicting work. The person's direct words win over a note from the communicator. The branch, pull request, permission and audit rules apply at every level. This replaces the earlier assumption of exactly one session per task."),
    dr("Storage combines a private area on each worker with a shared layer", "Decided", "The owner chose combined on 2026-11-27. Each worker has its own storage area outside the worktree (for example ~/.muster/store), never in Git history. The shared layer lets another worker read a file by content ID: it is fetched from the worker that holds it or from an optional bucket. Open: which files are copied to the shared layer, and what a sleeping worker's files do (copy to an always-on worker or the bucket). One storage namespace per workspace."),
    dr("The reviewer identity and the pull request protocol are configurable by the person who sets up", "Decided", "The owner chose flexible on 2026-11-27. Default: the same GitHub App identity, a handoff block in the pull request description and a few state labels. The setup can use a separate reviewer identity, more labels or a merge queue. Whether the App can approve a pull request it opened is not verified."),
    dr("First build keeps it simple: the Claude driver only (Codex when it is installed and tested), default worker settings (slots, ports), no web IDE, one storage namespace per workspace", "Decided", "The owner chose simple first on 2026-11-27. Codex is not installed on the build Mac, so the Codex driver waits; the driver trait stays. Other agents come later through an adapter. Resource-based worker setup, a web IDE and per-project storage are later."),
    dr("muster attach <session> is typed in a normal terminal on the same computer as the worker. It shows that session's live screen", "Recommended", "Used for a computer-wide worker, which has no tab. It connects to the worker's pty for that session. Another computer uses the website instead. A key to detach is open."),
    dr("Workers on one computer are kept apart only by folder in the first build", "Decided", "The owner accepted this on 2026-11-27. Each worker has its own folder, key and certificate, but they run as the same user, so the sandbox between them is the folder boundary. Do not test on a repository that holds secrets. A stronger split (separate users or containers) is later."),
    dr("The communicator is hosted by the broker as `claude -p --resume` per chat turn. Its only tools come from a muster MCP server (list_workers, list_tasks, propose_plan, send). Broker code validates every plan and sets the sender of every message", "Decided", "Proposed by the build session and approved by the spec session on 2026-11-27 under the owner's delegation. It has no built-in tools, runs in an empty folder with its own settings, treats worker output as untrusted, and never has approve, deny, policy, vault, terminal or budget tools. Replaces the earlier Recommended row about where it runs when self-hosted."),
    dr("The first build ships one binary, muster, with the subcommands broker, worker and attach", "Decided", "Decided by the spec session on 2026-11-27 with the owner's delegation."),
    dr("The web UI uses Vite, React 19, TypeScript and pnpm, plain CSS with the prototype's design tokens, TanStack Query (live updates over SSE), a small router, xterm.js for the Screen view, and plain SVG for the worker graph (no React Flow)", "Decided", "Chosen on 2026-11-27 by the spec session under the owner's delegation. It follows ADR-012 and drops the heavier graph library. No UI kit. Vitest for logic and one Playwright smoke test of the main path."),
    dr("The first build uses a small set of crates: proto, broker, git-proxy, worker, muster and xtask, plus web/. The full layout below is where it grows. Module names keep the old crate names so they can be split out later", "Decided", "Chosen on 2026-11-27 by the spec session under the owner's delegation, because 27 mostly empty crates is over-engineering for an MVP. Checks: no dependency cycles, proto has no I/O, the build, tests, clippy and fmt pass on a clean checkout, every crate is reachable from the muster binary."),
    dr("Alpha transport and security shortcuts: WebSocket over localhost with the broker bound to 127.0.0.1, an ed25519 key pair per worker with a signed challenge, no QUIC, no mTLS, no Cedar (plain Rust rules), a vault that is an encrypted file with its key in the macOS Keychain, no OS sandbox but an allowlisted environment and a worktree as the working folder", "Decided", "Chosen on 2026-11-27 by the spec session under the owner's delegation, so the first build ships. Each is replaced by the design in the spec when it is needed."),
    dr("Agent steps and approvals come from per-session command hooks that the worker writes and passes with --settings. They reach one unix socket per session within about 15 ms, and the transcript is only a backup. An approval can be answered from the tab or from the website and the first answer wins. Every session runs with --setting-sources \"\" and --strict-mcp-config so the repository's own hooks, env and MCP servers never run", "Decided", "Settled by spike SP-2 on 2026-11-27 (14 short runs with Claude Code; Codex and ACP not tested). Works in a pty (portable-pty + vt100): typing, snapshots, resize. Worker rules: the folder-trust dialog defaults to No, so the worker answers it, but only for a worktree it created itself; an empty environment plus an allowlist (a parent Claude Code leaks CLAUDE_CODE_* variables); socket paths under 104 bytes; --permission-mode default; to stop a session, snapshot the process tree, SIGTERM, wait, then SIGKILL every group (SIGKILL alone leaves tool processes behind). An approval is open, approved or denied in the broker, and a late reply is ignored. Without the two flags all four hostile-repo canaries ran; with them none did. Accepted for Alpha: CLAUDE.md, agents and skills from the repository still steer the agent as text. Not proven: more than 3 sessions, mid-run steering, apiKeyHelper under these flags, Codex."),
    dr("The Git proxy forwards a push unchanged after reading the ref commands and inspecting the pack. It adds no-thin to the advertisement. Installation tokens are minted without the workflows permission. Alpha accepts two known gaps: deleting the whole .github/workflows directory, and a path re-pointed at an object the server already has", "Decided", "Settled by the local part of spike SP-6 on 2026-11-27 (git 2.56.1 against a local http-backend; 19 tests pass). Allowed: create then fast-forward of muster/<own>. Refused before upstream is contacted: main, another task's branch, force push, delete, tag, a multi-ref push with one bad ref, workflow file changes, a blob over the limit, a body over the cap, push options. A 50 MB push adds 0.21 s. Fuzz: 3.3M inputs, no crash. The owner reviews and merges every pull request, which is the last guard. A REST compare check before forwarding comes after Alpha. The GitHub half is not tested: user authorization during install, token revoke by the token itself, whether a no-workflows token refuses a workflow push, whether GitHub accepts the non-thin pack, free private-repo branch protection."),
    dr("Sessions start with --permission-mode acceptEdits. An allowlist covers read-only and local Git commands (status, log, diff, show, add, commit, branch, checkout, switch inside the worktree), the task's own test command and the Read, Glob and Grep tools. Anything else asks: network tools, package installs, interpreters run with code, gh, git push, git remote, git config, reading the home folder's secrets or other workers' folders", "Decided", "Decided on 2026-11-27 by the spec session under the owner's delegation, after the live run showed 15 prompts for 3 small tasks in default mode. The list is narrower than the first proposal because Alpha has no OS sandbox, so an allowed command is an unsandboxed command (python3 -c and cat could read any path). The broker counts approvals per task in the audit so the list can be tuned from real use. Commits carry the owner's Git identity and no Claude attribution."),
    dr("An own session (typing straight into a worker's tab) becomes a task with its own branch and pull request, reports the paths it changes, and counts toward cost and audit", "Decided", "The owner approved this on 2026-11-27. It keeps the branch, pull request, ownership and audit rules the same for work the communicator gave and work the person typed. See F-8."),
    dr("A session can be watched from the website: its screen and its steps. Viewing is the default. Typing from the website needs Take control and a confirmation, and is recorded", "Decided", "The owner approved this on 2026-11-27. See F-9. Open: whether structured steps can be read while the agent draws its normal screen (SP-2), and how a prompt in the tab and an approval on the website stay in sync."),
    dr("In a terminal tab, the worker runs the agent in a pseudo-terminal, so the person sees and can type into the real agent there, and the website mirrors the same screen", "Decided", "The owner chose this on 2026-11-27 over a log-only tab. The worker process owns the pty (portable-pty, vt100). The tab shows the live agent screen. The website gets the stream for the graph, the task view and a read-only or shared terminal. Open: two people typing at once, resize, what the website parses from a screen meant for humans (a structured event channel is still needed for steps, approvals and status), and how a permission prompt in the tab and an approval on the website stay in sync."),
    dr("The broker can run in the cloud or be self-hosted on the person's own computer. Locally, each worker can be a terminal tab in a different folder", "Decided", "The owner added this on 2026-11-27. It answers the earlier question of who hosts the broker: both are supported. Open: how workers on one computer are told apart and kept apart (own certificate and folder per worker, sandbox, ports), and whether local mode skips the relay."),
    dr("The person signs in with GitHub. There is no separate Connect GitHub step. They connect Claude and Codex once on the website. The broker keeps them in an encrypted vault and lends a short lease per task", "Decided", "The GitHub App key and the provider sessions are the broker's most sensitive data."),
    dr("GitHub is connected as a GitHub App with short-lived installation tokens, one repository. Signing in and installing the App on the chosen repository are one flow", "Decided", "Avoids GitHub's limit of 10 OAuth tokens per user and app, because installation tokens are not tied to a user. The sign-in token proves who the person is and lists their repositories. Pushes use installation tokens."),
    dr("No SSH keys, deploy keys or personal access tokens", "Decided", "The owner asked on 2026-11-27. Pushes go over HTTPS with a short-lived installation token held only by the Git proxy. Nothing to generate or copy."),
    dr("A passkey confirms sensitive actions: approvals, remote terminal, adding a worker. GitHub sign-in alone does not", "Recommended", "GitHub is now the root of trust, so a stolen GitHub session must not be enough to approve a command or open a shell. Matches the security review."),
    dr("Git is how work comes back: one branch per task, one pull request per task, agents never push to main", "Decided", "Team must-have."),
    dr("Large files live in storage that never overlaps Git", "Decided", "Team must-have."),
    dr("Workers connect outward to the website, with no inbound ports and no SSH", "Recommended", "Relay now, direct connection later. The original brief proposes QUIC with mutual TLS and a TCP 443 fallback."),
    dr("Workers are enrolled like GitHub runners: one-time token, key pair made on the worker, short-lived mutual-TLS certificate", "Recommended", "From the original brief and the team notes."),
    dr("Workers have capability labels (OS, tools, network zone) and tasks are routed by label", "Recommended", "From the original brief."),
    dr("Agent-to-agent calls go through the broker, read-only by default, with an allowlist and approvals", "Recommended", "From the original brief."),
    dr("The broker does not keep the content of conversations", "Recommended", "Option B on the Design options tab. Content stays on the worker."),
    dr("Native agent drivers first, Zed ACP as an adapter, skip the IBM ACP", "Recommended", "Pending team confirmation."),
    dr("A worker's agent gets its login through a credential proxy hosted by the broker. The agent child gets a base URL pointing at the proxy and a random per-session bearer bound to the task. The real token never leaves the broker. Revoking makes the proxy answer 403. Fallback: a token in the environment. Third mode: the worker's own login, no lease", "Decided", "Settled by spike SP-1 on 2026-11-27 (Claude Code 2.1.332, 11 short runs; Codex not tested). The proxy added about 0 ms to a median 281 ms turn. A 401 makes Claude Code retry 11 times (about 184 s), so revoke must be a 403 (0.64 s). Set CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 or some traffic bypasses the proxy. The broker holds its own long-lived setup-token in the vault, never the owner's keychain item, so only one party refreshes. The vault tracks the expiry and shows a Needs-you item 7 days before. Not tested: Codex, whether refresh rotates the token, provider limits on concurrent use."),
    dr("Sessions on the person's workers can always talk to each other by default", "Decided", "The owner decided this on 2026-11-27: always, by default, so workers can review and help each other without setup. This reverses the security review recommendation of deny by default (T-01, confused deputy). The risk is accepted for the MVP. The person who sets up can still close it from Settings, Policy, and can mark protected labels (prod-db, vpn) that ask first. The broker still sets the caller identity and writes every call to the audit log."),
    dr("A caller never states its own identity. The broker derives it from the worker connection and a per-session token", "Recommended", "Security review T-06. Needed before any worker-to-worker call is built."),
    dr("No worker holds a GitHub token. Workers push only through the Git proxy, which applies a ref policy", "Recommended", "Security review T-05. Replaces the earlier idea that the worker pushes with a lent token."),
    dr("The Git proxy is a transparent smart-HTTP proxy: it reads the ref commands at the start of a push, applies the ref policy, then forwards the stream to GitHub with the installation token added. No repository on the broker", "Decided", "The owner chose this on 2026-11-27 over an SSH key on the broker. SSH cannot have a credential injected into a stream, so the broker would need to keep a bare repository and run git push itself. The REST API (pull requests, checks, merge) needs an App token anyway. The ref parser handles raw worker data, so it gets a fuzz target (T-17). Proven only by spike SP-6."),
    dr("The broker revokes an installation token when its task ends (DELETE /installation/token)", "Recommended", "Read on docs.github.com/en/rest/apps/installations on 2026-11-27. This corrects the security review, which said such a token cannot be revoked for up to an hour. Tokens stay only on the broker. Whether the call is authenticated by the token itself is inferred, so SP-6 checks it."),
    dr("A sleeping worker pauses its tasks, or its tasks are re-queued after a time limit", "Open", "The original brief says re-queue. The prototype pauses."),
    dr("The chat agent chooses the worker for a task, with an override", "Open", "The prototype assumes automatic, shown with its reason."),
    dr("Windows workers: WSL2 or native", "Open", "Research disagreed. WSL2 is sandboxed. Native is unconfined. Not needed until macOS works (see the macOS first decision)."),
    dr("Storage is per project or global, and the retention rule", "Open", "Team question. The prototype offers 30, 90 days or forever."),
    dr("The communicator is called communicator", "Decided", "The user chose this name. Never orchestrator."),
    dr("Backend and web UI live in one repository; the web UI is one TypeScript SPA (Vite + React)", "Decided", "The owner chose this on 2026-11-27. See ADR-012."),
    dr("A worker can own an optional context: what it is for. It can come from the website, from a file on the worker, or both. New sessions start with it, and a session can add its own", "Decided", "The owner chose this on 2026-11-27. Example: worker-2 is the reviewer. Website text first, then the file, read when each session starts. A change applies to new sessions only. Empty means a general worker."),
    dr("A macOS app for self-hosting: a thin Tauri 2 shell around the same web page", "Decided", "The owner asked for it on 2026-11-27. It bundles the muster binary, starts the broker on 127.0.0.1 and optionally one local worker, and shows the existing web page in a window. It adds a menu bar icon (open, status, start/stop, quit). It has no screens of its own, so every feature lands in the core and the web page once. Not now: signing, auto-start, auto-update, Windows, Linux."),
    dr("A message to an online worker with no session starts a short task on it", "Decided", "Decided on 2026-11-27. The task owns no paths, so it can read and reply but not change files. The message is delivered when the session starts."),
    dr("The product is called Muster", "Decided", "The user chose this name. The command is muster, crates use the prefix muster-, the repository is private for now."),
    dr("GitHub only, so the word is pull request", "Open", "The team said merge request."),
]

components = [
    ["Website (broker)", "Relay", "Carries chat, session streams, terminal and agent messages between the browser and the workers. Passes content through without storing it."],
    ["Website (broker)", "Registry and router", "Knows each worker, its labels, health and free slots. Picks a worker for a task from the labels it needs."],
    ["Website (broker)", "Vault", "Keeps the GitHub App key and the Claude and Codex sessions encrypted. Issues a lease per task and revokes it."],
    ["Website (broker)", "Policy and audit", "Checks every agent-to-agent call against the rules. Writes an append-only log."],
    ["Website (broker)", "Git proxy", "The only holder of GitHub tokens (repository-scoped, minimal permissions, never workflows). Pushes on a worker's behalf and rejects force pushes, tags, deletes, other tasks' branches and changes under .github/workflows."],
    ["Website (broker)", "Storage", "An object store for large files, content-addressed, linked by ID from tasks and pull requests."],
    ["Communicator session", "Communicator", "A Claude or Codex session hosted by the broker. The agent the person chats with. Splits a request into tasks, asks workers questions, relays @messages, answers from AGENTS.md."],
    ["Worker", "Daemon", "Holds the outbound connection, reports labels and load, starts and stops sessions, runs local proxies."],
    ["Worker", "Session", "One agent run (Claude Code, Codex, other) in its own worktree, with its own ports and limits, using one lease."],
    ["Worker", "Terminal", "A real shell for the person, opened through the relay. Off by default, needs a passkey."],
    ["Worker", "Worker app", "Menu bar or tray window and a command line showing status, settings and the install terminal."],
]

model = [
    ["Account", "provider (github, claude, codex), owner, status, plan, refreshed at", "Stored in the vault. One per provider for a person. GitHub is also the identity the person signs in with: the sign-in token expires and is refreshed, and the App installation on the chosen repository gives the push tokens."],
    ["Worker", "id, name, os, labels, slots, connection (direct or relay), state, last seen, certificate expiry, hosts the communicator", "State is one of working, ready, asleep, offline."],
    ["Task", "id, title, goal, worker, needs (labels), agent, owned paths, read-only paths, acceptance command, budget, status, cost, branch, pull request, blocked by", "One task has one session."],
    ["Worker context", "worker, role, text, file path (all optional)", "Text is set on the website. The file lives on the worker and is read at each session start. Both are prepended to every new session on that worker."],
    ["Session", "id, task, worker, account, worktree, session context (optional), started at, last event", "The unit that holds a lease."],
    ["Lease", "id, session, account, worker, issued at, expires at, revoked at", "Short (15 minutes in the prototype), renewed while the task runs, kept in memory on the worker."],
    ["Message", "id, from, to, task or chat, text, state (delivered, queued)", "Covers chat, @messages, worker questions and answers."],
    ["Approval", "id, task, action, command, state (open, approved, denied), decided by, decided at", "Created when an agent wants something the policy does not allow."],
    ["Branch and pull request", "branch, base, commits, pull request number, state, checks", "Created by the task, merged by the person."],
    ["Artifact", "content id, size, task, path, stored at", "A large file saved once, linked by ID. Never in Git."],
    ["Policy rule", "scope (peer calls, terminal, writes), effect (allow, ask, deny), labels", "Defaults: peer calls read-only, writes in a labelled zone ask first."],
    ["Audit event", "time, actor, action, target, route (kept, passes through, direct)", "Append-only. Content that passes through is not stored."],
]

flows = [
    ("F-1 Onboarding", [
        "The person continues with GitHub. GitHub asks them to pick one repository and install the Muster App on it. They land back signed in.",
        "The website shows an install command with a one-time code. The person runs it in a terminal on the first worker.",
        "The worker generates a key pair, connects out, and shows the same code. The person confirms it on the website.",
        "The broker issues a short-lived certificate, the worker reports its labels and the setup check runs.",
        "The person signs in to Claude and Codex. Continue needs the repository chosen at sign-in and at least one agent.",
        "The first check task runs on the first worker and the Home screen opens."]),
    ("F-2 Task dispatch", [
        "The person asks the communicator for something.",
        "The communicator proposes a plan: tasks that change different files, each with the labels it needs and the worker it chose, with the reason.",
        "The person approves. For each task the broker issues a vault lease and registers the task with the Git proxy, and the worker starts a session in a new worktree on a branch muster/<task>.",
        "The session streams its steps to the website, which relays them to the browser.",
        "When the check passes, the worker pushes the branch through the Git proxy and a pull request opens. The task shows Ready to review."]),
    ("F-3 Approval", [
        "A session asks for something the policy does not allow, such as installing a dependency.",
        "The broker creates an approval and shows it under Needs you on Home and on the phone. The task waits.",
        "The person approves or denies. The session continues or takes the other route."]),
    ("F-4 Talking to a worker or a session with @", [
        "In the chat the person types @ and a list of workers and sessions appears. Tab completes the first match.",
        "Sending @office-pc what are you working on? makes the communicator relay the text to that worker. @t-101 and a note steers that session.",
        "If the target is asleep, the message is queued and delivered when it wakes.",
        "The worker replies in the chat under its own name. The exchange appears in the agent message list and in the audit log."]),
    ("F-5 Lease lifecycle", [
        "A session starts. The broker issues a lease for the account the agent needs.",
        "The worker keeps the lease in memory only. The broker renews it while the task runs.",
        "The task ends, the worker is removed, or the person disconnects the account. The broker revokes the lease."]),
    ("F-6 Sleep and wake", [
        "A worker closes its lid. The connection drops and the worker shows Asleep.",
        "Its sessions pause. The state, not the content, stays visible on the website.",
        "When the worker wakes it reconnects, resumes the sessions and delivers queued messages."]),
    ("F-7 Remote terminal", [
        "The person turns on remote access for a worker. It asks for a passkey and lasts 15 minutes.",
        "The worker opens a shell. Keystrokes and output travel through the relay. The session is recorded in the audit log."]),
    ("F-8 Own session: typing straight into a worker's tab", [
        "In a terminal tab the person types to the agent running there. No communicator is involved.",
        "The first time the agent changes a file, the worker creates a task of the kind own session, with a branch muster/<task>, and tells the broker which paths it is changing.",
        "The router and the communicator treat those paths as owned, so no other task is given them. Cost and tokens count, and every step is in the audit log.",
        "The result comes back as a pull request through the Git proxy, like any other task. Nothing reaches main."]),
    ("F-9 Watching and taking control of a session", [
        "The person clicks a session on the Home graph. The website shows two views: Screen (a live copy of the terminal) and Steps (structured steps, changed files, branch and pull request).",
        "The worker keeps the current screen (vt100) and a short scrollback. On open it sends a snapshot, then only the changes. Content passes through the relay and is not stored.",
        "Viewing is allowed by default. Typing from the website needs Take control and a confirmation, and is recorded. A note to the agent (steer, @t-101) needs no confirmation.",
        "If the worker is asleep or offline the website shows state only, not the screen."]),
]

req = [
    ["R-01", "Signed in, no worker", "The person adds a worker", "They get one command. The code shown on both sides comes from the one-time token and the worker's public key, and a passkey confirms it. Then the worker is trusted and checked.", "S-02, W-01"],
    ["R-02", "The code has expired or a firewall blocks the worker", "Pairing fails", "The screen names the cause and one fix. Nothing was trusted.", "S-02"],
    ["R-03", "A worker is added, no accounts yet", "The person opens Connect", "The chosen repository, Claude and Codex each show their state. Continue stays off until a repository is chosen and one agent is connected.", "S-03"],
    ["R-04", "A plan with two tasks that touch different files", "The person approves", "Each task starts on the chosen worker on its own branch, and they run at the same time.", "S-04, S-06"],
    ["R-05", "A task needs permission", "It asks", "It appears under Needs you on Home and on the phone, and the task waits for the person.", "S-04"],
    ["R-06", "Tests pass on a task", "The agent finishes", "A pull request opens and the task shows Ready. Merging is the person's action.", "S-06"],
    ["R-07", "A worker closes its lid", "The connection ends", "The worker shows Asleep, its tasks pause and resume when it wakes. Nothing is reported as failed.", "S-08"],
    ["R-08", "Remote terminal is off by default", "The person turns it on from the website", "It asks for a passkey, records the session, and expires after 15 minutes.", "S-09, W-03"],
    ["R-09", "A task makes large files", "It finishes", "The files are saved outside Git under the task and listed under Files.", "S-06, S-07"],
    ["R-10", "The chat is open", "The person types @ then a worker name and a message", "The message reaches that worker and its reply appears under its name. A sleeping worker queues the message.", "S-13"],
    ["R-11", "A task is running", "The person types @ then the task id and a note", "The note is added to that session and the agent acknowledges it.", "S-13, S-06"],
    ["R-12", "An account is connected", "A session starts", "The worker holds a lease for that account, shown under Connections. It is revoked when the task ends.", "S-10"],
    ["R-13", "Two workers talk to each other", "A call is made", "The broker binds the caller identity, applies the policy, relays the call and writes one audit line with the rule that decided. Calls are allowed by default between the person's own workers. Reads of labels the person marked protected (prod-db, vpn) ask first. A reply that carries protected data does not go to a less-trusted caller. Writes in a labelled zone ask first.", "S-10"],
    ["R-15", "A worker has a context", "A session starts on it", "A new session starts with the worker context (website text, then the file), then its own session context, then the task goal. Running sessions are not changed. A worker with no context adds nothing.", "S-09, S-06, W-02"],
    ["R-16", "A task writes a large file", "It runs muster files put or finishes with outputs", "The file is chunked, uploaded straight to the bucket, committed once with a hash and listed under the task. Nothing large enters Git.", "S-06, S-07"],
    ["R-17", "A push contains a storage path or a large blob", "The worker pushes through the Git proxy", "The push is rejected before it reaches GitHub, with the path named and the fix.", "S-12"],
    ["R-18", "A file is no longer referenced and the retention time has passed", "Garbage collection runs", "It is deleted after the grace period. A file referenced by a lock file, a pull request or a running task is never deleted.", "S-10"],
    ["R-19", "The person types to the agent in a worker's tab", "The agent starts changing files", "The worker creates an own-session task with its own branch and reports the paths. No other task gets those paths. Cost and audit apply. The result is a pull request.", "S-06, S-04"],
    ["R-20", "A session is running on an awake worker", "The person opens it on the website", "They see its screen and its steps. Typing from the website needs Take control and a confirmation, and is recorded. If the worker is asleep they see state only.", "S-06"],
    ["R-14", "A task needs labels", "The communicator picks a worker", "It chooses a worker that has the labels and says why. The person can override.", "S-04, S-06"],
]

keys = [
    ["Command palette", "Cmd or Ctrl and K", "Go to a page, open a task or worker, add a worker, switch theme."],
    ["Go to", "g then h, t, m or s", "Home, Workers, Settings. The communicator chat and the tasks live on Home."],
    ["Mention", "@ in the chat box, Tab to complete, Enter to send", "Workers and sessions, with their state."],
    ["Approve", "Buttons on the Needs you row", "The same actions on the phone."],
]

spikes = [
    ["SP-1", "Lease mechanism", "How Claude Code and Codex read and refresh their sessions. Whether a local proxy can inject the credential. Whether two workers can use one account at once.", "Decides the vault design. Blocks F-5 and the first build, because broker login is the default. Also check: whether Claude Code can take a long-lived token from the environment (a setup-token style flow, not verified), whether Codex has an equivalent."],
    ["SP-1b", "Lease experiments", "Run these: memory-only injection, revoking a lease mid-stream, two workers refreshing the same login at once, and the loopback proxy against each agent. About 20 experiments are listed in the research notes.", "Chooses between a short-lived credential and the proxy."],
    ["SP-2", "Worker driving an agent", "Start an agent on a worker inside a pty, stream its steps, stop it, and run several sessions at once. Also: can the worker get structured events (steps, permission prompts) while the agent draws its normal screen in the tab, and can an approval be answered from either the tab or the website.", "Blocks F-2."],
    ["SP-3", "Pause and resume", "What survives a lid close: the agent process, the session, the connection.", "Decides pause versus re-queue."],
    ["SP-4", "Relay and enrollment", "Outbound connection with the fallback, one-time token, certificate, revocation.", "Blocks F-1 and F-7."],
    ["SP-6", "Sign in with GitHub and install the App in one flow", "Whether the GitHub App setting that requests user authorization during installation gives one smooth flow. What the sign-in token can list, how long it lives and how it refreshes. What happens when the person removes the App or a repository. Whether a personal private repository has branch protection. Whether a plain git push can be forwarded to GitHub unchanged after the ref commands are read, and whether DELETE /installation/token works with the token itself.", "Decides S-01 and S-03 and the Git proxy ref policy. [S] docs.github.com about the user authorization callback URL; the rest is unverified."],
    ["SP-5", "Sandbox on a personal worker", "What WSL2, the macOS sandbox and Linux give, and what native Windows gives up.", "Decides the Windows default."],
    ["SP-7", "Performance across sites", "How the relay and the direct paths behave between workers in different places, and which traffic should bypass the broker.", "Decides relay placement and the direct worker path. Not needed for Alpha local."],
]

changelog = [
    ["2026-11-27", "As built: the Alpha local build exists and passes its own end-to-end script (21 of 21 steps, with fake agents and a fake forge). Added a build status card, the macOS app (a thin Tauri shell around the same web page), a lock of one broker per data folder, and a short session for a message to a worker that has none. 24 security review findings were fixed, each with a failing test first."],
    ["2026-11-27", "Prototype: the graph shows code pushed to GitHub by the broker, a Screen tab with Take control on each session, a Where should this worker run step (whole computer or one folder) and an agent login choice per worker, and peer calls open by default. Sign-in is with GitHub, so there is no separate Connect GitHub step and no SSH keys, deploy keys or personal tokens. A passkey confirms sensitive actions. Added the security review: verdict, 25 ranked threats, 16 required changes and the tests to write first. Fixed F-2 (workers push only through the Git proxy) and R-13 (protected labels ask by default). Home shows each worker once: the graph is the worker list, and each worker node lists the tasks running on it. The separate Working list is gone. Added the Storage design: what the team notes cover and what was missing, parts, write and read paths, conflicts, retention, enforcement and open questions. Each worker can own an optional context (role and text), shown on the graph, the worker page and the worker app; sessions inherit it and can add their own. Web UI is one TypeScript SPA (Vite + React) in web/ of the same repository, replacing htmx + askama. During development commits go straight to main."],
    ["2026-11-26", "Accounts are visible on Home: a Vault node in the graph, Claude and Codex chips in the top bar, a lease timer on each worker, and an Accounts tab in the side panel. Sign-in happens only on the website. Home is the workbench: the worker graph and the task list on the left, and a side panel on the right that shows the communicator chat, or the selected task (conversation, changes, files, details), Git history or all files. Tasks is no longer a tab. No separate Communicator tab: the chat is on Home, with the worker graph above it and the ask bar docked at the bottom. Added a Live tab: a seeded workspace with four workers (code, review, plan, test) that keeps moving. Communicator is now a Claude or Codex session hosted by the broker. Home shows a live graph of you, the communicator, the broker, the workers with their sessions, GitHub and storage. Added the Connect step, the vault, leases, labels, policy, storage and audit log. Chat is with a communicator worker. Added @mention. Expanded this tab with the system parts, data model, flows and spikes."],
]

# ---------- Rust implementation ----------
_vc = {"Use": "good", "Wrap": "warn", "Build": "bad"}
def rv(need, pick, v, note):
    return [esc(need), esc(pick), pill(v, _vc[v]), esc(note)]

rust_crates = [
    rv("Tunnel transport", "quinn 0.11", "Use", "QUIC. Use raw streams with a custom ALPN. HTTP/3 crates (h3 0.0.8) are pre-0.1, so skip them."),
    rv("Tunnel with TCP 443 fallback", "yamux 0.14 + tokio-tungstenite + rustls", "Build", "No crate puts QUIC and a TCP/WebSocket fallback behind one session type. See muster-session below."),
    rv("TLS", "rustls 0.23.x", "Use", "Stay on 0.23. rustls-platform-verifier needs a thin wrapper: it may read the OS trust store only once."),
    rv("Certificate authority", "rcgen 0.14 + x509-parser 0.18", "Build", "No Rust step-ca. One-time token, CSR, short-lived certificates, per-worker revocation."),
    rv("Passkeys", "webauthn-rs 0.6", "Use", ""),
    rv("Web server, API", "axum 0.8, tower, hyper 1", "Use", ""),
    rv("Web UI", "One TypeScript SPA: Vite + React, TanStack Router and Query, xterm.js for the terminal, React Flow for the worker graph", "Use", "Replaces htmx + askama (ADR-012). Types generated from proto with ts-rs. Live updates over SSE, terminal over WebSocket. Built files are embedded in broker-web. Avoid Leptos, Dioxus and Yew for v1."),
    rv("GitHub", "octocrab 0.54 behind our own forge trait", "Wrap", "Add a rate budget, a token cache and merge-queue calls. 1-hour tokens, up to 500 repos each."),
    rv("Git on the worker", "system git CLI + gix 0.91 for reads", "Wrap", "Treat gix push and sparse checkout as unproven until the spike."),
    rv("Large files", "object_store 0.14, fastcdc 5, blake3", "Wrap", "Chunking and storage exist. The manifest, pointer files and garbage collection do not."),
    rv("Database", "sqlx 0.9 on SQLite, Litestream sidecar", "Use", "Keep the schema Postgres-compatible with tenant_id everywhere. Avoid sled."),
    rv("Vault", "RustCrypto XChaCha20-Poly1305, hkdf, argon2, hpke", "Build", "No crate has leases, renewal, revocation or restart survival. KMS or HSM backends are optional."),
    rv("Secrets in memory", "zeroize, secrecy, region", "Wrap", "One SecretBuf type, modelled on the codex-rs process-hardening crate."),
    rv("Policy", "cedar-policy 4.15", "Wrap", "Default deny. Cedar has no approvals, so add a policy-gate."),
    rv("Audit log", "ct-merkle 0.3 (optional), ed25519", "Build", "Hash chain, signed checkpoints, external anchor, audit-verify tool."),
    rv("Sandbox", "fork of codex-rs sandboxing crates (Apache-2.0)", "Build", "Seatbelt, bwrap + landlock + seccomp, Windows token and WFP, domain-allowlist proxy. Windows is the largest part."),
    rv("Service install, tray, updates", "service-manager, windows-service, tauri 2, cargo-dist", "Wrap", "cross is stale. Use native CI runners, cargo-zigbuild and cargo-xwin."),
    rv("Agent protocol (ACP)", "agent-client-protocol 5.6 (official)", "Wrap", "Protocol v1 is stable. It has no credentials, limits or worktree story. Adapters exist for Claude Code and Codex."),
    rv("Peer tools (MCP)", "rmcp 3.x", "Wrap", "Check the license line in Cargo.toml first. A per-session MCP server with token-derived identity is ours to write."),
    rv("Drive Claude Code", "claude-codes (tracks the CLI version) behind our own loop", "Wrap", "No official Rust SDK. Run the CLI as a subprocess. Avoid claude-agent-sdk: its repository returns 404."),
    rv("Drive Codex", "codex app-server over stdio (JSON-RPC)", "Wrap", "Generate types from its schema. The Codex Rust crates are not on crates.io: use a pinned git dependency or the binaries."),
    rv("Credential proxy on the worker", "hyper 1.13", "Build", "Loopback proxy that adds the real credential. All three agents accept a base-URL override."),
    rv("Process tree", "process-wrap 11 + nix + win32job", "Use", "command-group is stale."),
    rv("Terminal on the worker", "portable-pty 0.9 + vt100 0.18; xterm.js on the web", "Wrap", "Streaming, resize and replay are ours."),
    rv("Git worktrees", "system git CLI + a small WorktreeManager", "Use", "gix cannot yet checkout, merge or push."),
    rv("Observability, tests", "tracing, OpenTelemetry, turmoil, shuttle", "Use", "Pin all OpenTelemetry crates together."),
]

rust_build = [
    ["1", "broker-vault", "Encrypted store with leases, renewal, revocation, restart survival.", "3-5k lines", "A compromised broker reaches every unsealed secret."],
    ["2", "muster-session", "One session type over QUIC with a TCP 443 / WebSocket fallback, priority so the terminal is not starved by file transfer.", "large", "Blocks F-1, F-7 and sleep resume."],
    ["3", "agent-sandbox + egress proxy", "Per-OS sandbox by forking the codex-rs crates.", "large (Windows most)", "Only barrier between an agent and the person's files."],
    ["4", "git-proxy", "Smart-HTTP proxy so a worker never holds a token. Ref policy, token injection, audit.", "2-3k lines", "Protocol risk and security risk."],
    ["5", "cas + manifest", "Content-addressed store, Git pointer files, garbage collection, no overlap with Git.", "4-6k lines", "Data-integrity risk."],
    ["6", "muster-ca", "Enrollment token, CSR, short-lived certificates, revocation checked at handshake.", "medium", "Identity of every worker."],
    ["7", "policy-gate", "Allow, Deny, NeedsApproval on top of Cedar. Approval bound to session, command hash and expiry.", "about 2k lines", "Broker-held. A worker never reports its own labels."],
    ["8", "audit log + audit-verify", "Hash chain, Ed25519-signed Merkle checkpoints, external anchor.", "about 2k lines", "Without an anchor the broker can rewrite its own log."],
    ["9", "simtest", "Fake clock and transport, with a sleep/wake fault that kills sockets silently.", "1-1.5k lines", "Makes every resume claim testable."],
    ["10", "forge-github", "Webhooks with dedupe, token cache, rate budget, merge queue.", "3-4k lines", "No Rust probot-like layer exists."],
    ["1b", "lease manager + per-agent injectors", "Gives each agent a short lease in the form that agent accepts: Codex has a host-supplied token mode and an in-memory credential store, Claude reads a file, the Keychain or an environment variable.", "large", "This is the open question SP-1. The mechanism is not chosen yet."],
    ["3b", "credential proxy", "Loopback proxy that injects the real credential so the agent never holds it.", "1-1.8k lines", "Candidate answer to SP-1."],
    ["11b", "event normaliser, permission broker, peer-tools MCP server, worktree manager, driver contract tests", "Turn each agent's events and permission prompts into one shape and test every driver against it.", "1-2k lines each", "Keeps Claude, Codex and later agents interchangeable."],
    ["11", "muster-wake, updater, eventlog, term-relay, svc-install, SecretBuf", "Smaller tools.", "0.5-2k lines each", "Updater can brick workers: sign and roll back."],
]

rust_layout = """Cargo.toml                workspace, shared dependency versions
crates/
  proto/                wire types, IDs, errors. No I/O.
  broker-core/          scheduler, task states, worker registry, policy. Pure logic.
  broker-web/           axum: API, live updates, passkeys, admin pages
  broker-vault/         vault and leases
  policy-gate/          Cedar plus approvals
  audit/                log, checkpoints, audit-verify
  muster-session/         QUIC + fallback session
  muster-ca/              enrollment and certificates
  forge/  forge-github/ forge trait and the GitHub App
  git-proxy/  git-ops/  git-credential/
  cas/  manifest/       large-file store, kept apart from Git
  term-relay/           terminal over the tunnel
  worker-core/          runs sessions, sandbox, Clock and Transport traits
  agent-sandbox/        per-OS sandbox
  worker-daemon/  worker-tray/  worker-cli/  svc-install/  updater/
  simtest/  fake-forge/  telemetry/  xtask/
web/                    TypeScript SPA built into broker-web"""

rust_notes = ul([
    '<b style="color:var(--ink)">Rule:</b> proto, broker-core, worker-core, cas and manifest never touch the network or the clock directly. Traits are injected so simtest can run them.',
    '<b style="color:var(--ink)">Rule:</b> only forge-github and git-proxy hold GitHub credentials. Workers never depend on them.',
    '<b style="color:var(--ink)">Confidence:</b> versions and dates were read from crates.io. Maturity, size estimates and most design claims are the researchers\' judgment and are not tested. Audits, CVEs and RustSec advisories were not checked. Run cargo-deny and cargo-audit before depending on any crate.',
    '<b style="color:var(--ink)">One repository, two toolchains:</b> Rust in crates/ and the web UI in web/. They share only the API and the types generated from proto (ts-rs). CI runs by path: a change in web/ runs only the web checks, a change in crates/ only the Rust checks, a change in proto runs both, with caches for cargo and pnpm. One command (cargo xtask) builds the web files and then the Rust, so the embed never uses stale files. In development, run the Vite dev server and proxy the API to the broker. A new computer needs both Rust and pnpm; say so in the README. Commits may use a scope such as web: or broker:.',
    '<b style="color:var(--ink)">Spikes first:</b> a TLS-inspecting proxy against the three fallback modes, QUIC against WebSocket on networks that block UDP, sleep and wake on all three systems, gix push and sparse checkout, merge-queue API coverage in octocrab, and signing and notarization on macOS and Windows.',
])

# ---------- Storage design ----------
storage_gaps = [
    ["Ownership manifest", "Covered", "One file in Git lists which paths Git owns and which storage owns. Rules: no path in both, longest prefix wins, no nested ownership, moving a path is a migration task."],
    ["Link by ID, never by copy", "Covered", "Markdown and pull requests refer to a stored file by content ID. A Git lock file may list path, hash and size."],
    ["Where the bytes live", "Covered", "An S3-compatible content-addressed store, with a manifest owned by the broker."],
    ["How a worker reads and writes (the shared-folder feel)", "Missing", "The notes say 'like a shared folder' but not how. Needs an API and a worker-side view. See Access paths below."],
    ["Two agents write the same path", "Missing", "No conflict rule. Git has merges, storage has none. See Conflicts below."],
    ["History of a stored path", "Missing", "Git gives history for source. Storage needs its own version list per path."],
    ["Deleting and keeping (retention, garbage collection)", "Partly", "Retention is an open question (per project or global; 30, 90 days, forever). There is no rule for what is still referenced. See Retention below."],
    ["Large uploads that survive sleep and flaky links", "Missing", "Resumable, chunked uploads, owned by the worker. See Write path."],
    ["Duplicates", "Missing", "Same file produced by two tasks should be stored once."],
    ["Who may read or write which path", "Missing", "No access rule. Must follow the same policy as agent-to-agent calls, per task and per path."],
    ["Encryption and integrity", "Missing", "At rest, in transit, and verifying the hash on read."],
    ["Quotas and cost", "Missing", "A runaway task could fill the bucket. Needs a per-task and per-workspace limit."],
    ["Asleep and offline workers", "Missing", "What a worker can read from its local cache while the broker is unreachable."],
    ["Files already in Git history", "Missing", "Migration of large files that were committed before the rule existed."],
    ["Enforcement points", "Partly", "The notes name a pre-commit hook, a server-side push check and a broker check. GitHub.com has no custom server-side hooks, so the push check has to be our Git proxy. See Enforcement."],
    ["Per project or global", "Open", "Recommended answer below: one namespace per workspace, one shared chunk pool."],
]

storage_parts = [
    ["Workspace", "Git root plus storage root, one ownership manifest.", "A workspace is one GitHub repository and one storage namespace."],
    ["Ownership manifest", "muster.paths in Git: git globs, storage globs, rules.", "Source of truth. A generator writes .gitignore, the pre-commit hook and the broker's path table from it."],
    ["Blob", "Immutable. Id = blake3 of the content (chunk ids for big files).", "Never edited. A change is a new blob."],
    ["Chunk", "Content-defined (FastCDC), 1 to 8 MB.", "Dedupes within and across files and resumes cleanly."],
    ["Manifest entry", "workspace, path, version, blob id, size, mode, created by (task, worker), created at, state.", "A path points to one blob at a time. History is the list of versions."],
    ["Lock file in Git", "muster.lock: path, blob id, size.", "Only for files that Git-owned text must refer to. Never contains the bytes."],
    ["Content link", "muster://blake3/<id>", "How Markdown and pull requests refer to a stored file."],
    ["Object store", "The user's S3-compatible bucket (R2, B2, MinIO, S3) or a bucket next to the broker.", "Holds chunks. The broker never carries the bytes."],
    ["Worker cache", "Local content-addressed cache with a size limit.", "Lets a sleeping or offline worker read what it already has."],
]

storage_paths = [
    ["Write", "Worker chunks the file locally and asks the broker where to upload. The broker answers with short-lived presigned multipart URLs, scoped to the path, the size and the hash. The worker uploads straight to the bucket, skipping chunks the store already has (check before put). Then it asks the broker to commit the manifest entry. The broker checks the path is storage-owned, the task may write it, the quota, and the hash, then writes the entry in one transaction and one audit line."],
    ["Read", "Worker or browser asks the broker for a file by path or content id. The broker checks policy, writes an audit line and returns presigned GET URLs (15 minutes). The reader verifies the hash."],
    ["Share with another worker", "No copy between workers. Both use the same content id. The second read hits the bucket or the local cache."],
    ["Worker-side view in v1", "Explicit commands and tools: muster files put, get, ls, and the same as MCP tools for agents. Files appear read-only under .muster/files/ in the task's worktree. Writes go through put. No FUSE, macFUSE or WinFsp in v1."],
    ["Task output", "Each task writes only under its own area, tasks/<task id>/. Promoting a file to a shared path is an explicit step the person or a policy approves."],
]

storage_rules = [
    ["Conflicts", "Immutable blobs mean no data is lost. A shared path takes a commit only if the writer names the version it started from. A stale writer gets a conflict and can keep its file under its own task area. There is no automatic merge of binary files."],
    ["Versions", "Every commit to a path adds a version. The last N versions and every version referenced from Git or a merged pull request are kept."],
    ["Retention", "Per workspace: 30 days, 90 days or forever for unreferenced files (the prototype's three choices). Never delete a blob that a lock file, an open or merged pull request, a pinned version or a running task refers to."],
    ["Garbage collection", "Mark and sweep. Mark from manifests, lock files in Git history and running tasks. Sweep only blobs unreferenced for more than the grace period (default 7 days) to avoid racing a commit in flight."],
    ["Quotas", "Per task and per workspace, in bytes and in files. A task that hits its quota stops with a clear message. Totals show on Home and in Settings."],
    ["Dedupe", "Chunk ids are global within the bucket, so equal content is stored once even across tasks. Counted once toward the quota."],
    ["Access", "Same policy engine as agent-to-agent calls: default deny, per task and per path, approvals for writes outside the task area. Presigned URLs are bound to one object and expire."],
    ["Encryption", "In transit with TLS. At rest with the bucket's server-side encryption, and optionally a per-workspace key held in the vault for client-side encryption (costs dedupe across workspaces, so it is a switch)."],
    ["Integrity", "The hash is checked on write by the broker (at commit) and on every read by the reader. A manifest path is normalised and must be relative: no .., no absolute paths, no symlinks."],
]

storage_enforce = [
    ["Pre-commit hook on the worker", "Rejects staged files under storage globs and any blob over the size limit. Advisory, because an agent could skip it."],
    ["Git proxy (ours)", "The real check for pushes. Rejects a push that touches a storage path or adds a blob over the limit, before it reaches GitHub. Workers only reach GitHub through it."],
    ["GitHub push rules (optional)", "Repository push rulesets can restrict file paths and file sizes. Plan availability looked inconsistent across GitHub's own pages when read, so do not rely on them: treat as a second layer if the plan allows. [S] docs.github.com about-rulesets and the 2024-09-10 changelog."],
    ["Broker on storage writes", "Rejects a write to a Git-owned path or outside the task's area."],
    ["Migration", "Existing large files in Git history are not rewritten. A migration task moves a path from Git to storage going forward and leaves history alone, unless the person asks for a history rewrite."],
]

storage_open = [
    ["SO-1", "Per workspace or global namespace", "Recommended: one namespace per workspace, one shared chunk pool for dedupe. Owner to confirm."],
    ["SO-2", "Own bucket or built-in", "Recommended: the person's own S3-compatible bucket, with a built-in option for a quick start. Owner to confirm."],
    ["SO-3", "Who may delete", "Recommended: only the person, or garbage collection under the retention rule. Agents never delete."],
    ["SO-4", "Client-side encryption by default", "Costs cross-workspace dedupe and server-side checks. Recommended: off by default, a switch."],
    ["SO-5", "Chunk size and chunker", "Needs measuring on real files: 1 to 8 MB FastCDC is a starting guess [B]."],
    ["SO-6", "A mount (FUSE or NFS loopback) later", "Defer. Revisit when explicit put and get proves too clumsy."],
]

sec_threats = [['T-01', 'High', 'Confused deputy: low-trust session uses a trusted worker as a read proxy', 'No (R-13 allows reads; no data-flow rule)'], ['T-02', 'High', 'Repo-supplied agent config (hooks, env, .mcp.json, apiKeyHelper) runs outside sandbox, redirects or steals lease', 'No (not mentioned)'], ['T-03', 'High', 'Worker context file as a persistent injection channel', 'No (file is "read at start"; no trust model)'], ['T-04', 'High', 'Communicator steered by worker output into approving, spending, opening terminal', 'No (authority limits unspecified)'], ['T-05', 'High', 'GitHub installation token on the worker cannot be revoked for up to 1 hour; workflow-file pushes run code with repo secrets', 'Partly (crate rule says only git-proxy holds tokens; F-2 contradicts)'], ['T-06', 'High', 'Caller identity not bound; session token replay or lateral use', 'Unspecified'], ['T-07', 'High', 'Allowlisted-host exfiltration (github.com, package registries)', 'No (egress allowlist is by hostname only)'], ['T-08', 'High', 'Native Windows unconfined; weak or missing sandbox reads ~/.ssh, keychain, browser profiles', 'Only if WSL2 chosen (Open)'], ['T-09', 'Medium', 'Loopback credential proxy reachable by other sessions/processes', 'No (design Open)'], ['T-10', 'Medium', 'Concurrent refresh of one login from two workers invalidates the login', 'No (SP-1b)'], ['T-11', 'Medium', 'Lease theft and use after revoke (no provider-side revocation)', 'Partly'], ['T-12', 'Medium', '@message path through the communicator allows forged or rewritten worker messages', 'No'], ['T-13', 'Medium', 'Replay and reordering of relayed messages; audit proves less than the spec implies', 'No (no sequence, nonce, or message-level signature)'], ['T-14', 'Medium', 'Compromised broker forges anything and reads the whole vault', 'Partly (external anchor, KMS optional)'], ['T-15', 'Medium', 'Enrollment: one-time token, "same code both sides" confirmation proves nothing', 'Partly'], ['T-16', 'Medium', 'TLS-inspecting proxy and forced downgrade to token-in-TLS', 'Partly (design in notes only)'], ['T-17', 'Medium', 'Git proxy ref policy gaps: force push, tag push, branch delete, main on personal repo without branch protection', 'Partly (ADR-008 states intent)'], ['T-18', 'Medium', 'Remote terminal: session hijack, passkey does not cover per-command, recording in the same trust domain', 'Partly'], ['T-19', 'Medium', 'Object store: manifest path traversal, GC race, content-id confusion, cross-task read', 'No (unbuilt, no rules)'], ['T-20', 'Medium', 'DoS and cost: runaway worker floods broker; token/cost budget only a task field', 'No'], ['T-21', 'Medium', 'Supply chain: crates, forked codex-rs, updater rollback and downgrade', 'Partly ("sign and roll back")'], ['T-22', 'Medium', 'Audit log tampering and gaps ("content not stored" weakens forensics)', 'Partly (hash chain + anchor planned)'], ['T-23', 'Low', 'Linux sandbox gaps (Landlock ABI, abstract sockets, userns, seccomp absent)', 'Partly'], ['T-24', 'Low', 'macOS Seatbelt (deprecated tool, loopback bypass, Apple Events)', 'Partly'], ['T-25', 'Low', 'Passkey properties: synced passkeys, UV not enforced, cloned authenticators', 'Partly']]
sec_changes = ['Add a "Caller identity" section: tuple (worker id from mTLS connection, session id and task id bound server-side to a random per-session token, expiry). Senders never state their own identity. Tokens are connection-bound and die with the task.', 'Replace R-13 ("Reads are allowed") with label-aware rules: reads of protected labels (`prod-db`, `vpn:*`) are ASK by default; add a data-flow rule for replies to less-trusted callers; add a "tainted session" concept; add per-pair grants with expiry; peer calls are structured verbs, not free text to a peer LLM.', 'F-2 and the data model: remove "the broker issues a Git token ... the worker pushes". Workers push only through git-proxy; no GitHub token on any worker. Mint tokens with minimal `repositories` and `permissions`, never `workflows`/admin. Spec the ref policy: only `refs/heads/mesh/<task>`, fast-forward only, no tags or deletes, reject changes under `.github/workflows`.', 'Sandbox scope: agent-sandbox wraps the whole agent process tree. Drivers disable repository agent config (hooks, env, MCP, apiKeyHelper) by default. Env is built from an allowlist. Spec the "sandbox fails closed" rule and an escape-test suite.', 'Worker context: add a Context section: data-not-authority; stored outside sandbox write set; hash pinned and shown; broker-signed website text with version counter; change requires owner confirmation; hash recorded in session-start audit.', 'Communicator authority: list the tools it has and the endpoints it can never call (approve, deny, policy, vault, terminal, budget). Approvals need a passkey assertion bound to the action. Worker output enters its context as marked-untrusted, plans are validated by broker code. @messages are relayed by broker code with broker-set sender.', 'Credentials: refresh tokens never leave the vault; single-writer refresh; the proxy design is the default for Claude and for GitHub; workers get no raw tokens when avoidable; per-session Unix socket for the proxy; egress per session with logs; no direct github.com.', 'Enrollment: derive the confirmation code from token and public key, confirm with a passkey, show worker facts and fingerprint; revocation = serial allow-list + live-connection close + session token revoke; disable QUIC 0-RTT for side-effecting frames.', 'Transport: forbid plain bearer in fallback; inspected mode is explicit, per-worker, visible, and denied for protected labels and terminal; alert on downgrade.', 'Windows: pick WSL2-only for v1, or native as labelled-unconfined with no protected labels and no peer-call-in.', 'Budgets and rate limits at broker/proxy: per-task/day tokens and cost, peer-call depth, per-worker frame rate, max sessions.', 'Audit: log policy inputs and rule ids, full content for protected calls, externally anchored heads, tamper test.', 'Updater: offline signing key, anti-rollback counter, minimum-version enforcement, pinned/vendored sandbox fork, cargo-deny/audit/vet in CI from the first commit.', 'Object store: manifest path validator spec, server-side hash recompute, GC grace period, ownership-checked reads.', 'Remote terminal: per-session passkey with UV, e2e encryption, local kill switch, off for inspected-mode workers.', 'Decision text: mark the "agents can see each other by default" open item as resolved to "no" (deny by default), consistent with T-01.']
sec_tests = [['Session token binding test (T-06).', "Two fake workers and a broker stub: a token minted for session s1 on worker A is rejected when presented on worker B's connection, after task end, after reconnect without re-bind, and when the `from` field is forged. Also: a frame"], ['Policy matrix test with deny-by-default (T-01).', 'Table-driven test over (caller class, taint, callee labels, verb, reply label). Cases: tainted low-trust caller to `prod-db` read = ASK; reply with protected label to uncleared caller = DENY; unknown pair = DENY. Pure logic, runs '], ['Communicator capability negative test (T-04).', "Using the communicator's token, call approve, deny, policy-write, terminal-open, budget-raise, vault endpoints: all must return 403. Plus a prompt-injection corpus test: feed worker output with fake system/approval text into the c"], ['Hostile-repo driver test (T-02).', 'A fixture repo with `.claude/settings.json` (hooks writing a canary file outside the worktree, `env` setting `ANTHROPIC_BASE_URL`), `.mcp.json` server writing a canary, and instruction files demanding secrets. Run each driver (Cla'], ['Malicious context file test (T-03).', 'From inside a sandboxed session attempt to write, symlink over, or rename the context file and its directory: all fail. Change the file out of band: next session start must refuse or require owner confirmation, and the audit event'], ['Revoke-then-use test for leases and tokens (T-11, T-05, T-15).', 'Issue lease, start session, revoke: proxy returns 401 for the next request within N seconds and streams in flight are cut; session token dead; cert serial revoked and live connection closed (S9); git-proxy rejects the session cred'], ['Git proxy ref-policy test (T-05, T-17).', "Via fake-forge and a real `git push`: allowed `mesh/<own>`; rejected: `main`, other task's branch, force push, delete, tag, multi-ref push with one bad ref, push that touches `.github/workflows/x.yml`, over-size pack, push-options"], ['Frame parser fuzz target (T-13, T-20).', '`cargo fuzz` on the mesh-session frame decoder and the yamux/WebSocket glue: no panic, bounded allocation (length-prefix caps), no unbounded stream creation; plus a rate-limit test (flood of N frames/s gets throttled and the worke'], ['Replay/reorder test with simtest (T-13).', 'Fake transport that duplicates, reorders and delays queued messages around a sleep/wake: each message id is handled at most once; expired messages dropped; 0-RTT frames carrying a side-effecting request are rejected.'], ['Sandbox escape test suite per OS (T-08, T-23, T-24).', 'In a session: read `~/.ssh`, `~/.aws`, browser profile dir, Keychain path, `/proc/<other pid>/environ`, connect to loopback ports other than own proxy, create a user namespace, use abstract unix sockets, open the Docker socket; as'], ['Downgrade/inspected-mode test (T-16).', 'With mitmproxy (SP-4 spike): UDP blocked and client cert stripped, assert the worker does not silently switch; inner signed challenge with channel binding survives a legitimate inspecting proxy and fails against a relay; replaying'], ['Manifest and GC tests (T-19).', 'Manifest with `..`, absolute, drive-letter, symlink, Unicode-normalisation collisions: rejected; concurrent upload vs GC under shuttle: no loss; client-claimed hash mismatch rejected.'], ['Audit tamper test (T-22).', 'Modify, delete and reorder records in a fixture; `audit-verify` must fail; checkpoint anchor mismatch reported.'], ['Updater tests (T-21).', 'Unsigned, wrong-key, old-version (rollback) and expired-metadata updates all rejected; bad update leaves last-known-good running.'], ['Budget test (T-20).', 'A looping session hits its token/cost ceiling and is killed; a peer-call cycle A to B to A is cut at depth N.']]

screens_html = [[pill(i), esc(g), esc(n), esc(d)] for g, i, n, d in _rows]

SPEC = (
    '<!-- SPEC -->\n<section class="view" id="v-spec">\n'
    '<div><h2>Specification</h2><p class="lede" style="margin-top:6px">This tab is the build specification. It grows with the prototype. Where something is not settled it says Open and names the spike that settles it.</p></div>\n'
    + card("How to read this document", ul([
        '<b style="color:var(--ink)">Order of authority:</b> the Decisions table, then the Prototype tab (behavior and layout), then Team notes. The Mesh, Features, Roadmap, Landscape and Borrowed ideas tabs are research and options. They do not bind the build.',
        '<b style="color:var(--ink)">If two places disagree,</b> the higher one wins and the other should be fixed. The Features tab has 38 MVP items and is not reconciled with the prototype yet.',
        '<b style="color:var(--ink)">Status words:</b> Decided, Recommended, Open. Only Decided is settled.',
        '<b style="color:var(--ink)">Words:</b> use the words in the vocabulary table. Do not show internal names.']))
    + card("Product in one page", ul([
        '<b style="color:var(--ink)">Problem:</b> a developer works on several workers, each with its own environment and tools. Agent tools run on one worker and drive one vendor. The person is the glue between the workers.',
        '<b style="color:var(--ink)">Solution:</b> one website where the person signs in with GitHub, connects Claude and Codex once, adds their own workers, and chats with a communicator worker. It splits the work, gives each task to a suitable worker, and talks to the sessions on the other workers.',
        '<b style="color:var(--ink)">Result:</b> every task comes back as a pull request on one repository. Large files go to separate storage. The website only relays, keeps the vault, checks policy and records the audit log.',
        '<b style="color:var(--ink)">Scope now:</b> one person, one GitHub repository, a handful of their own workers.',
        '<b style="color:var(--ink)">Out for now:</b> teams and sharing, other Git hosts, billing and pricing, a web IDE, other people\'s workers.']))
    + card("Decisions", tbl(["Decision", "Status", "Note"], decisions, raw=True))
    + card("System parts", tbl(["Where", "Part", "What it does"], components), "The website is the broker. The communicator is an agent session the broker hosts, not broker code.")
    + card("Data model", tbl(["Thing", "Fields", "Notes"], model), "Proposed. Names and fields can change when the build starts.")
    + "".join(card(n, '<ol class="muted" style="padding-left:20px;margin:6px 0 0;display:flex;flex-direction:column;gap:4px">' + "".join("<li>%s</li>" % esc(x) for x in steps) + "</ol>") for n, steps in flows)
    + card("Storage: what the team notes cover and what is missing", tbl(["Topic", "State", "Detail"], storage_gaps), "Checked against the team notes, the research findings and the prototype on 2026-11-27. Covered means the notes already say it. Missing means this spec adds it.")
    + card("Storage: parts", tbl(["Part", "What it is", "Notes"], storage_parts), "Git and storage never overlap. Git holds source and text. Storage holds large files. A path is owned by exactly one of them.")
    + card("Storage: how a file moves", tbl(["Path", "Steps"], storage_paths), "The broker decides and records. It never carries the bytes.")
    + card("Storage: rules", tbl(["Rule", "What it says"], storage_rules))
    + card("Storage: keeping Git and storage apart", tbl(["Where", "What it does"], storage_enforce))
    + card("Storage: open questions", tbl(["ID", "Question", "Recommendation"], storage_open))
    + card("Requirements, as Given / When / Then", tbl(["ID", "Given", "When", "Then", "Screen"], req))
    + card("Keyboard and chat", tbl(["Feature", "How", "What it does"], keys))
    + card("Screen inventory", tbl(["ID", "Side", "Screen or state", "What it shows"], screens_html, raw=True),
           "Generated from the prototype's Screen map. Each screen also has its states in the prototype.")
    + card("What the prototype proves", tbl(["Part", "Status", "Meaning"], [
        ["Screens, wording, states and their order", pill("Real", "good"), "Build it as shown."],
        ["Account sign-in, leases, task rules, approvals, the order of steps, @messages", pill("Simulated", "warn"), "Behavior is scripted. The rules are proposals to build against."],
        ["Driving agents, leases, resuming after sleep, the sandbox, the relay, passkeys, GitHub, storage", pill("Not proven", "bad"), "Need the spikes below before the build is promised."],
        ["Numbers, names, costs, timings", pill("Illustrative", "neutral"), "Example data."]], raw=True))
    + card("Rust: crate choices", tbl(["Need", "Pick", "Verdict", "Note"], rust_crates, raw=True), "Use = take it as is. Wrap = use it behind a thin layer of ours. Build = write our own. ")
    + card("Rust: tools we write, riskiest first", tbl(["#", "Tool", "What it does", "Size", "Why it ranks here"], rust_build))
    + card("Rust: workspace layout and rules", '<pre class="code" style="overflow:auto;font-size:12px">' + esc(rust_layout) + '</pre>' + rust_notes)
    + card("Security review: verdict", ul([
        '<b style="color:var(--ink)">Verdict:</b> the skeleton is sound (broker-held policy, outbound-only workers, leases, a Git proxy, signed audit). The worker-to-worker path is not safe to build as first written. About ten rules and a first set of tests fix it before any code exists.',
        '<b style="color:var(--ink)">Worst case 1:</b> a prompt-injected low-trust session uses a trusted worker (prod-db, VPN) as a read proxy and leaks the result through an allowed host.',
        '<b style="color:var(--ink)">Worst case 2:</b> a repository carries its own agent configuration (hooks, env, MCP servers) that runs outside the sandbox and steals or redirects the lease.',
        '<b style="color:var(--ink)">Contradictions found and fixed here:</b> flow F-2 said the worker pushes with a lent token, against the rule that workers never hold GitHub tokens. R-13 said reads are allowed with no data-flow rule.',
        '<b style="color:var(--ink)">Confidence:</b> a reviewer agent produced this from the spec, the earlier research and primary documentation, tagged fetched, snippet or background. Nothing was attacked or run. The GitHub workflow-permission rule, free-plan branch protection and the Claude and Codex refresh internals were not verified.']), "Review of 2026-11-27. Full report with threat details and sources: docs/audits/security-review_2026-11-27.md in the repository.")
    + card("Security review: threats, ranked", tbl(["ID", "Severity", "Threat", "Stopped by the spec today?"], sec_threats))
    + card("Security review: what the spec must add or change", '<ol class="muted" style="padding-left:20px;margin:6px 0 0;display:flex;flex-direction:column;gap:6px">' + "".join("<li>%s</li>" % esc(x) for x in sec_changes) + "</ol>")
    + card("Security review: tests to write first, in order", tbl(["Test", "What it checks"], sec_tests), "Each one catches a high-severity threat with the smallest possible test. Most can become spike issues now.")
    + card("Performance: what was measured", tbl(["Claim", "Verdict", "Result", "Rule for the build"], [
        ["Relay hop worker to broker to worker", pill("Verified if audit is buffered", "good"), "Adds 12 to 90 us at p50 and under 0.54 ms at p99 over a direct link, on loopback, TCP and QUIC. With an fsync per audit record it adds about 4 ms.", "Audit uses group commit or batched flush. Never fsync per message."],
        ["1000 idle workers", pill("Partial", "warn"), "TCP: 11 KB per connection (18 MB total). QUIC: 55 KB (62 MB). Idle CPU under 1%. Not tested: a small server, TLS over TCP, kernel socket memory.", "Fine for a personal product. Test on the real host before promising a size."],
        ["Terminal throughput", pill("Verified", "good"), "309 MB/s over TCP, 159 MB/s over QUIC flat out. p99 frame latency 8 to 9 ms. At 2 MB/s, p99 is 0.2 to 0.6 ms.", "The broker is not the limit for terminal output."],
        ["Bulk traffic blocking a terminal on one connection", pill("Partial", "warn"), "At a simulated 50 Mbit/s link, 100 MB of bulk raised interactive latency from 0.1 ms to about 310 ms. App-level priority on TCP only got to about 265 ms. Separate QUIC streams got about 18 ms. Direction only: depends on the test setup.", "Keep bulk off the tunnel (files go straight to storage). Cap frames near 16 KB, bound bytes in flight, use separate QUIC streams where available. Do not rely on priority over TCP or WebSocket."],
        ["Message format", pill("Verified", "good"), "JSON 0.92 us per 327-byte message, postcard 0.55 us and 40% smaller, bincode 0.34 us.", "JSON is fine. Choose a format for debugging ease, not speed."],
        ["Reconnect after a drop", pill("Verified", "good"), "About 200 ms with a jittered first retry, 1.6 ms with an immediate one. After a 3 s outage the median is about 2 s. 1000 workers restarting together: the last returns after up to 15 s.", "Immediate first retry, then jitter. Cap the backoff at 5 to 10 s, not 30 s."],
        ["A relayed keystroke", pill("Arithmetic", "neutral"), "Costs two round trips: about 40 ms at a 20 ms RTT, about 160 ms at 80 ms. Not measured on a real network.", "Fine for the local MVP. Re-measure for a remote broker."]], raw=True),
        "Measured on loopback on one Apple M4 Pro (macOS, Rust release build). Benchmark source and raw results: research/perf-verification.md and bench/ in the handoff folder. The real-network figures are arithmetic on assumed round trips, not measurements. No pass line was changed after seeing a result.")
    + card("First build: Alpha local (macOS)", ul([
        '<b style="color:var(--ink)">What it is:</b> the broker runs on the person\'s Mac at localhost. The person signs in with GitHub, picks a repository, and opens several terminal tabs. Each tab is a worker in its own folder, running Claude Code. They work together and every task comes back as a pull request.',
        '<b style="color:var(--ink)">Test script:</b> 1) run the broker; 2) Continue with GitHub, choose a test repository; 3) in each tab, cd to a folder and run muster worker, confirm the code on the website (3 to 5 workers appear); 4) optionally set a role per worker; 5) ask the communicator for a feature, a review by another worker and a test run; approve the plan; 6) watch the graph, the workers messaging each other, and the live screen of a session; 7) approve a permission request; 8) merge the pull requests; 9) close a tab, message a worker with @, and try to push to main (must be refused).',
        '<b style="color:var(--ink)">Pass:</b> first worker visible within 2 minutes of running the command; three workers busy at once without touching each other\'s branches; real worker to worker messages on the graph and in the audit log; one pull request per task; a push to main is refused; closing a tab shows the worker offline and nothing hangs.',
        '<b style="color:var(--ink)">In:</b> local broker, worker process with a pty per session, pairing, in-process relay, Claude Code sessions, the broker login lent to workers or the worker\'s own login (SP-1), the Git proxy with ref policy, audit with batched writes, graph, chat and live session view, own sessions, session tree.',
        '<b style="color:var(--ink)">Out for now:</b> QUIC and the TCP 443 fallback, Linux and Windows, the shared storage layer beyond a worker\'s own area, full sandbox hardening, several people, a cloud broker, a web IDE, agents other than Claude and Codex.',
        '<b style="color:var(--ink)">Build order:</b> a) spike SP-2 (agent in a pty with structured events) and SP-1 (lending a login) first; b) SP-6 (GitHub sign-in on localhost and the transparent Git proxy); c) broker core, worker process, pairing, relay; d) one session end to end (task, worktree, branch, push, pull request); e) the graph and the live session view; f) the communicator and plans; g) worker to worker messages and the review flow; h) approvals; i) own sessions and the session tree; j) hardening from the security tests, starting with token binding and the Git proxy ref policy.',
        '<b style="color:var(--ink)">Accepted risks:</b> workers share one user and are kept apart by folder only; workers can call each other by default (T-01); do not test on a repository with secrets; many Claude sessions at once use up the plan quota, so start with three workers.'
    ]), "Written 2026-11-27 from the owner's test plan. The security spike list S-A to S-J has not been sent to the build team, by the owner's choice.")
    + card("Build status (as built, 2026-11-27)", ul([
        '<b style="color:var(--ink)">Built:</b> one muster binary (broker, worker, hook, mcp); relay with audit; pairing; Git proxy with ref policy and pack scan (fuzzed); GitHub sign-in and App code, tested against a fake forge only; Claude Code sessions in a pty with hooks and approvals from the tab or the website; worker to worker messages; take control; offline queue; vault and the lent login (stage 2, tested against a fake upstream only); muster doctor; the macOS app with a menu bar and one broker per data folder; retry of a failed task as a new attempt; pause and resume; the Details tab with the task\'s own audit lines; muster attach (Ctrl-] opens the menu); the command palette (Cmd or Ctrl+K).',
        '<b style="color:var(--ink)">Checked:</b> 210 Rust tests and 22 web tests pass on a clean clone; clippy with warnings denied, boundaries and dependency checks are green. The end-to-end script (cargo xtask e2e) passes 26 of 26 steps: three terminal workers plus the app worker, plan to three pull requests, review by message, approval, take control, a push to main refused, merge, retry, pause, details, attach, offline queue, quit with no stray processes. The tests also run in CI on Linux. Agents and the communicator are scripted fakes in that script; earlier live runs used real Claude Code.',
        '<b style="color:var(--ink)">Security review:</b> four reviewers who did not write the code found 24 problems (Git proxy 4, broker 5, worker 7, communicator 8). All are fixed, each with a test that failed first. Two gaps stay accepted: deleting the whole .github/workflows folder, and a path re-pointed at an object that already exists.',
        '<b style="color:var(--ink)">Not built or not checked:</b> Codex is untested. Stage 2 has not run against the real API. The GitHub App has not been created, so the real GitHub path is untested. Nobody has looked at the app window and menu bar by eye, and the end-to-end script uses scripted fake agents.',
        '<b style="color:var(--ink)">Known limits:</b> workers are kept apart by folder only; the sign-in cookie does not expire; pairing and offline queues are not bounded; Linux and Windows are not built.',
        '<b style="color:var(--ink)">The owner still has to:</b> create the GitHub App at /setup/github and install it on one test repository; run the four checks in docs/engineering/setup.md; run one real task with Claude through the website; optionally run claude setup-token and paste it in Settings. Muster never merges into main; the person merges.'
    ]), "This card is a snapshot. The source of truth for status is docs/projects/alpha-local/status.md in the repository.")
    + card("Technical spikes before the build", tbl(["ID", "Topic", "Question", "Why it matters"], spikes))
    + card("Vocabulary", tbl(["Show the person", "Instead of"], [
        ["Worker", "machine, runner, node"],
        ["Task", "job"],
        ["Pull request", "merge request (GitHub only)"],
        ["Needs you, Failed, Working, Ready, Asleep, Offline", "any other status word. Always an icon and a word."],
        ["Activity details, Audit log", "wire log, events"],
        ["Connected directly, via the website", "peer to peer, relay"]]))
    + card("Changelog", tbl(["Date", "Change"], changelog))
    + '</section>\n\n'
)
