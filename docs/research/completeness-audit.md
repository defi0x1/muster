# Completeness audit: Agent Runner Mesh prototype

Inputs read: proto2/proto3.js (all state, step and view functions, SCREENS map of 31 rows), proto2/spec.py (13 decisions, R-01..R-08), mesh/index.before-merge.html (feature catalog evaluated with its PATCH layer: exactly 38 MVP rows, Team notes with 11 requirements). Screenshots glanced (home9.png). Ids below use the prototype's own: S-01..S-12 website, W-01..W-05 machine app.

Legend: SHOWN = a screen or state visualizes it. WEAK = only mentioned in text or log, or no real control. MISSING = not in the prototype. N/A = internal, nothing for a person to see.

## 0. Headline findings

1. The happy path is well covered (pair, repo, plan, approve, run, PR, merge, sleep/resume). The prototype is thin on everything that happens when the path is not happy, and on anything done twice (second week of use).
2. Largest holes: no storage setup (S-07 lists files but nothing says where the bucket comes from, who owns it, how big it is), no way to create a task outside chat, no failed/queued/blocked task story beyond one static "failed" state, no offline/login-expired/error states, no usage and cost view beyond four tiles, no search or keyboard help, no sign-in for a returning user (the "Sign in" button runs sign-up).
3. Settings has seven tabs but most are read-only text. Real controls exist only in Notifications (3 toggles), Chat (machine picker) and machine settings.
4. spec.py claims the Features tab is "not reconciled"; this audit gives the reconciliation in section 1.
5. Spec inconsistency to fix: Decisions say machines "pause" on sleep (Open row) but the Features catalog says "re-queue after a long window". The prototype pauses forever with no timeout and no "give up and move it" control.
6. Wording drift: Concierge says "Both tasks cost $1.31" while the phone shows a fixed "$1.31 spent today" even when no tasks ran (hard-coded in vPhone).

## 1. Traceability matrix

### 1a. The 38 MVP features

| # | MVP feature | Status | Where in prototype | Gap / what to add |
|---|---|---|---|---|
| 1 | One-connection worker enrollment | SHOWN | S-02 (waiting, confirm, checks, paired), W-01 | Fine. Add "scan QR / open link on the machine" alternative only if cheap. |
| 2 | Proxy and private CA support | WEAK | S-02 firewall-blocked state only | No proxy field, no CA option, no "test connection" button. Add an "Advanced: proxy and certificate" disclosure in the add-machine wizard and Machine settings. |
| 3 | Capability labels and routing | WEAK | Machine card shows Where and OS; plan card says "Runs on X, because ..." | No labels shown or editable, no override of the chosen machine (an Open decision in spec). Add label chips on machine and "Change machine" on the plan card. |
| 4 | Ephemeral per-task workspaces | WEAK | Task Details "Work area: its own copy of the repo" | No path, ports or disk shown; no cleanup. Show workspace path, ports, disk used on Task details, with "clean up" after merge. |
| 5 | Agent-agnostic runtime over ACP | WEAK | Agent name per task and per login row | No agent picker, no versions, no mix of Claude and Codex in one plan choice. Add agent chip and version to machine and task; "Agent" select on New task. |
| 6 | Shared repo and shared folder | SHOWN | S-07 All files; Task files tab; "read-only at .mesh/files/t-id/" | Folder view mentioned only. Fine for v1. |
| 7 | AGENTS.md and instruction layering | WEAK | Concierge cites AGENTS.md once; file tree lists it | No place to see which instructions a task got. Add "Instructions it received" row in Task details. |
| 8 | Peer directory and call_peer | WEAK | Home "Agents talking to each other" (5 latest) and task "Questions it asked" | Only Concierge to machine shown. No directory of who can call whom, no machine to machine, no rate limit view. Add an "Agents" strip to the Activity screen. |
| 9 | Structured hand-off contract | SHOWN | Plan card and Task Details (owned, read-only, done when, budget) | Good. Editing the contract before approval ("Change the plan") has no destination state. |
| 10 | Scoped short-lived Git tokens | SHOWN | S-03 text, task wire log, Settings > Repository | Text only; acceptable. |
| 11 | Deny-by-default call graph | MISSING | none | Add one read-only "Who may talk to whom" line (default: through the Concierge only) in Settings > Agents. |
| 12 | Isolation tiers with dispatch refusal | SHOWN | Machine protection badge; Windows WSL2 vs native choice in wizard | No state where dispatch is refused because a machine is unconfined. Add one rejection reason on the plan card. |
| 13 | Egress proxy and allowlists | WEAK | W-02 sentence "Network access starts closed" | No allowlist, no "agent wants to reach host X" approval. Add network request as an approval kind and an allowlist list in Machine settings. |
| 14 | Repo trust levels | MISSING | none | Add a "Trust this repository?" step in S-03 (one checkbox, default off for forks) and a row in Settings > Repository. |
| 15 | Approval inbox with risk tiers | SHOWN (thin) | Home Needs-you rows, phone sheet | Missing risk label, expiry, "approve for this task", history of past approvals, deny with a reason. |
| 16 | Budgets and kill switch | WEAK | Budget text on plan and Details; Stop button | No global cap, no daily cap, no "stop everything" button, no budget-reached failure. Add to Settings > Limits and a "Stop all" on Home. |
| 17 | Fleet dashboard | SHOWN | S-08, Home fleet tiles, live map | Good. Home is dense; keep. |
| 18 | Single binary and 15-minute start | WEAK | One-line install command | No elapsed-time or onboarding checklist. Add a 4-step checklist on Home until done. |
| 19 | Git provider adapters | SHOWN (GitHub only) | S-03 | Intentional. Say so once in S-03. |
| 20 | Branch per task, worktree per session | SHOWN | S-12 Git history, branch field, gitMini | Good. |
| 21 | Merge-request messaging between workers | WEAK | Hub messages; PR card | The machine-readable block in the PR description is not shown. Show it on the PR card (data field description_block). |
| 22 | Storage layer for large files | WEAK | S-07 All files, Task files tab, "your storage" node in the map | No setup (which bucket, credentials, who pays), no quota, no upload progress or failure state, no download/preview/delete. Biggest storage gap. |
| 23 | Immutable storage versions | WEAK | Files show hash, size | No "sealed" state, no versions, no link to the PR that references them. Add sealed badge and git_ref column. |
| 24 | Multi-provider connections | WEAK | Login rows per machine (Claude Code, Codex) | Only two providers, state is always "Signed in". Add expired and not-installed states and a "how to sign in again" instruction. |
| 25 | Worker onboarding like a runner | SHOWN | S-02, R-01, R-02 | Good. |
| 26 | Mutual broker and worker authentication | WEAK | Code match step; "renews its own access every 24 hours" line | No cert expiry, rotation, revoke or "machine removed from trust" state; Remove is one button. Add cert/trust section in Machine settings and a revoked state. |
| 27 | Communicator role | SHOWN | Home chat, Settings > Chat host picker | No state where the host machine is asleep beyond a notice; no failover UI. Add "Concierge unavailable: move it to home-server" state. |
| 28 | File-ownership planner | WEAK | Owned paths on plan card | The overlap case (reject or serialize) is not shown. Needs the queued state "Waiting: src/export/** is owned by t-202". |
| 29 | Task object | SHOWN | S-06 | Missing amendments timeline and the full set of states (see section 2). |
| 30 | Verification on the worker | SHOWN | Task Details check; ver field | Good. Add "verify failed" in-flight state visible in task list. |
| 31 | Worker liveness, leases and resume | SHOWN | S-08 asleep, W-05, steps 12 and 13 | No lease timeout and no "move this task to another machine" option. |
| 32 | Autostart and sleep holds | SHOWN | Machine settings (stay awake, start at login) | Add "Staying awake because t-201 is running" line on machine card. |
| 33 | Preflight checks when adding a worker | SHOWN | S-02 setup check lines, first-check task t-100 | Failed preflight (git missing, agent not signed in) is not shown. Add one failed check row. |
| 34 | Metadata-only relay | SHOWN | Settings > Privacy, "passes through, not stored" labels | Good. |
| 35 | Plain-language repo access request | SHOWN | S-03 | Good. |
| 36 | Worker login status panel | SHOWN (happy only) | Machine overview, W-02 | Needs expired / signed out / not installed states with a fix line. |
| 37 | One event schema, native drivers | N/A | internal | Nothing to show. |
| 38 | Pending decisions survive reconnects | WEAK | Wire-log line "anything queued while asleep is replayed" | Show that an open approval stays visible with "re-sent when office-pc woke up". Add one line on the approval card. |

Count: SHOWN 17 (incl. thin ones), WEAK 17, MISSING 2 (11, 14), N/A 1 (37), plus 1 intentional narrowing (19, counted SHOWN).

### 1b. The team's 11 requirements

| # | Requirement | Status | Where | Gap |
|---|---|---|---|---|
| 1 | Git management, workers talk via merge requests (must) | SHOWN | S-12, S-06 Changes, PR card, R-03, R-05 | No conflict / failing-checks / "changes requested" PR states. No "merge" failure. |
| 2 | Storage layer, no overlap with Git (must) | WEAK | S-07, R-08 | No setup, quota, errors, ownership rule explanation ("this path is Git, this is storage"). Add Storage as a Files screen header with bucket and usage, plus the rule text. |
| 3 | Any agent can talk to any other, optional mission | WEAK | Home agent feed | Only hub-and-spoke shown. No open/closed visibility, no charter field. Show worker to worker messages in the feed (dataset has two) and one visibility setting. |
| 4 | Remote control without SSH (core) | SHOWN | S-09 Remote access, R-07 | No active-session banner, no recording playback, no session end state. Add session banner with countdown and End. |
| 5 | Runner-style onboarding, mutual auth (security critical) | SHOWN (WEAK for revoke) | S-02, R-01, R-02 | See #26. |
| 6 | Web IDE with git graph (nice to have) | WEAK by design | S-12 graph, diff, file tree | Skip the IDE; spec already says out of this version. |
| 7 | Auto-setup to fit machine resources | WEAK | Slots, CPU/MEM bars, preflight | No "profile chosen" explanation (why 2 slots). Add one line "2 tasks at once, chosen from 8 CPU cores, 16 GB". |
| 8 | Communicator worker | SHOWN | Home chat | See #27. |
| 9 | Multiple provider subscriptions (core) | WEAK | Agent login rows | See #24. |
| 10 | Worker is a VM hosting many sessions | WEAK | "slots", tasks per machine on card | Show running/slots as "1 of 3 sessions" and the per-session list on the machine card. |
| 11 | Broker is a web app, workers are own machines, one repo | SHOWN | whole prototype | - |

## 2. Missing screens and states: recommendation per item

Principle: the owner wants few screens, so only 2 new primary screens are proposed (Activity, Files gets promoted from sub-view). Everything else is a state, tab, drawer or overlay.

| Production need | Present now? | Recommendation | Where and what to build |
|---|---|---|---|
| Settings with real controls | 7 tabs, mostly read-only | Section of Settings (rework, no new screen) | Cut to 5 sections: Account (passkeys list with Remove, sign out everywhere, delete account), Repository and storage (repo, trust level, bucket, quota, retention, disconnect), Chat and agents (host machine, visibility open/closed, default agent, default budget), Limits (per task cap, daily cap, kill switch), Notifications (3 toggles + quiet hours + channel). Advanced stays. |
| Notifications / inbox | Needs-you strip on Home, phone sheet, 3 toggles | State of Home plus a bell drawer | Bell in top bar with unread count and 5 recent items (data: notifications). Needs-you stays the actionable list; the bell is the history. No new screen. |
| Task creation outside chat | none | Overlay (modal) | "New task" button on Tasks and Cmd+K: goal, repo branch, machine (Auto or pick), agent, owned paths (prefilled by Concierge, editable), budget. Submit shows the same plan card as in chat. |
| Task detail states | running, needs, in_review, done/merged, failed (static), paused, stopped | State of Task detail | Add distinct, designed states: Queued with reason ("waiting for src/export/** from t-202", "waiting for free slot", "machine offline"), Blocked/Needs input (approval card inline, question card inline), Paused (machine asleep, with "Move to another machine" after N minutes), Failed (cause, three recovery buttons from failure.options), Stopped (who, reason, "Restart as new task"), Verify failed (retrying, round 1 of 2), Done with files only (R-08), PR changes-requested, PR conflict. |
| Error and offline states | firewall, expired code, asleep | State of existing screens | Add: broker unreachable banner (global, "Reconnecting... your machines keep working"), machine offline > 1 h (distinct from asleep, with last seen and a "Troubleshoot" list), login expired (machine card + task start refusal), storage upload failed (retry), GitHub token or app revoked (Home repo bar goes warn), Concierge host asleep, update failed. One reusable banner component, not screens. |
| Loading skeletons | none | State | Skeleton rows for Tasks, Machines, Files and chat history streaming "Content is stored on X (asleep)" (already exists for sleep). Pure styling; add to 3 lists only. |
| Permission / approval flows | one dependency approval | State of Home + Task detail + phone | Approval card kinds: command, network host, file outside owned paths, remote terminal, "trust this repo". Fields: risk, command, cwd, reason, expires, options (once / this task / deny), history (resolved list under Activity). |
| Search / command palette | none | Overlay, one component | Cmd+K: jump to task, machine, file, branch; actions: New task, Add machine, Stop all, Open terminal. Replaces needing a search page. |
| Keyboard shortcuts | one global keydown for the demo | Overlay | "?" opens a 10-row cheat sheet (also lists Cmd+K, g then h/t/m/f, a/d on an approval, Esc). Skip custom remapping. |
| Activity / audit log | per-machine wire log in Advanced, Audit exists in state only | New primary screen: Activity (tabs: Audit, Agents, Usage) | Audit = who did what (six example rows in data). Agents = all agent-to-agent messages with task filter (today only 5 on Home). Usage = cost (next row). |
| Usage and cost view | 4 tiles on Home, cost per task | Tab of Activity (Usage) | Today/week/month, per machine, per agent, 7-day bars, caps and the caveat "estimate from each agent; subscriptions are not billed per token". |
| Storage browser | S-07 list | Promote to primary screen: Files | Header: bucket, used / quota, retention. Table: path, task, size, hash, sealed, linked PR. Row actions: download, copy link, delete (with "referenced by PR" warning). States: uploading (progress), upload failed, storage unreachable, quota near full, empty. Add the explicit rule card "Git holds code, Files holds large files; a path is never in both". |
| Sign-in and session management | "Sign in" runs sign-up; passkeys list static | State of landing + Settings > Account | Landing: Sign in vs Create account differ; add "Use passkey on this device", "Use a code from my phone" and "Lost my passkey" recovery. Settings: devices list with last used, revoke. Session expired state. |
| Onboarding checklist | stepper in setup stage only | Section of Home (collapsible card) | 5 steps: account, first machine, repository, storage, first task; each with Done / Do it. Disappears when complete. Storage is the new step. |
| Help | none | Overlay | "?" menu: Quick start, What each status means, Troubleshoot a machine, Report a problem (copies a diagnostics bundle), version. No help screen. |
| Machine management extras | overview, remote, activity, settings | State/section of Machine detail | Labels editor, proxy/CA, cert expiry and revoke, update available/wait for idle, stay-awake reason, remote session banner. |
| Remote terminal session end | terminal exists | State | Session countdown banner, End button, "recording saved" row in Audit. |
| Git screen | S-12 | Merge into Repository (see IA) | Add PR states and conflict display, one "Merge" with confirm. |
| Per-task usage detail | cost on Details | Section of Task detail | Tokens/min/review rounds used vs budget as three bars; "Increase budget" button on failed budget. |
| Team, sharing, billing, web IDE | none | Skip for v1 | Out of scope per spec. |
| Custom keymaps, themes, i18n | none | Skip for v1 | - |

## 3. Proposed information architecture (10 primary screens)

Top-level left nav (7 items) plus Setup (first run) and two drill-downs. Bell, Cmd+K, Help live in the top bar as overlays.

| # | Screen | Purpose | States to design |
|---|---|---|---|
| 1 | Setup (first run, no nav) | Landing, sign in/up, add machine wizard, connect repository, connect storage | landing; sign-in returning; create account; wizard: waiting, confirm code, checks, paired, firewall, expired, preflight failed, proxy options; repo: intro, GitHub consent, trust level; storage: choose bucket, test, ok, failed |
| 2 | Home | Chat with Concierge, Needs you, live strip, onboarding checklist | no machine; checklist in progress; calm; needs you (approval, question, failed, review); Concierge host asleep; broker unreachable banner; plan card (proposed, approved, rejected, overlap-serialized); typing |
| 3 | Tasks | List grouped by attention, filters (status, machine), New task overlay | empty; list (all 8 states); filter empty; loading; New task overlay |
| 4 | Task detail (drill from Tasks) | One task: Conversation, Changes, Files, Details tabs | queued (with reason); working; needs input (approval or question inline); verify failed retrying; paused (machine asleep); in review (PR open, checks passing/failing, conflict); merged; done files-only; failed (3 recovery actions); stopped; machine asleep content notice |
| 5 | Machines | Fleet cards and add machine entry | none; all online; one asleep; one offline; login expired; update available; at capacity |
| 6 | Machine detail (drill) | Overview, Remote access, Activity, Settings tabs | overview; remote off, asking passkey, session live with countdown, ended, unavailable (asleep); settings with labels, proxy, cert, remove; revoked |
| 7 | Repository | Git history, branches, pull requests, merge; replaces S-12 and the repoBar link | graph; branch list; PR list with checks; conflict; disconnected |
| 8 | Files | Storage browser and usage | empty; list; uploading; upload failed; quota near full; storage unreachable; delete confirm with reference warning |
| 9 | Activity | Tabs: Audit, Agents (agent-to-agent), Usage (cost, caps) | empty; filtered by task; cap reached; kill switch on |
| 10 | Settings | Account and devices, Repository and storage, Chat and agents, Limits, Notifications, Advanced | each section with real controls; sign-out everywhere confirm |

Overlays (not screens): Approval sheet (phone and desktop), New task, Command palette, Shortcuts, Help, Bell drawer, Confirm dialogs (merge, delete file, remove machine, stop all).

Machine app (small): keep W-01..W-05; add W-06 "Update available / waiting for idle" and a "Signed out of Claude Code" state in W-02. No new screens.

Nav rule: Home, Tasks, Machines, Repository, Files, Activity, Settings = 7 items. If that is still too many, merge Repository into Tasks as a segmented view (it already is: S-12 is reached from Tasks), which gives 6 and 9 screens total counting Setup and the two drill-downs.

## 4. Data model the UI needs

All ids are strings; times ISO 8601 UTC.

**Task**: id, title, goal (immutable), amendments[] (events), status (queued | working | needs_input | verifying | paused | in_review | done | merged | failed | stopped), status_reason, blocked_by (task id | approval id | machine:id), machine, agent, why_machine, created, started, updated, owned_paths[], readonly_paths[], accept_cmd, budget {tokens, minutes, review_rounds}, used {same}, cost_usd, progress_pct, current_step, branch, pr (number | null), verify {ok, summary, ran_at}, artifact_ids[], approval_ids[], events[] (t, kind step|tool|note, text), failure {code, message, options[]}, stopped_by, stop_reason, workspace {path, ports[], disk_mb}, instructions_received[].

**Machine**: id, name, kind, where, os, arch, status (online | sleeping | offline | revoked), conn (direct | relay), last_seen, agent_ver, update, slots, running, cpu, mem, disk_free_gb, sandbox, hosts_concierge, always_on, stay_awake_during_tasks, start_at_login, accepting_tasks, remote_access, remote_session {user, started, expires, recorded}, labels[], agents[] {name, ver, login (signed_in | expired | signed_out | not_installed), expires, mode}, paired, cert_expires, hold_reason, proxy {url, ca}.

**Agent message** (chat plus agent to agent): id, t, kind (user | agent | a2a | system | event), from, to, x, task, plan[] (task ids), visibility (chat | agents_only).

**Branch / PR**: commit {sha, branch, msg, author, task, at}; branch {name, ahead, behind, task, pr, checks, mergeable, note}; pr {number, title, branch, task, state (open | merged | closed), files_changed, additions, deletions, checks, description_block, opened, merged, review_state}.

**Artifact**: id, task, path, size_mb, hash, type, sealed, stored_at, version, git_ref (PR it is linked from), upload progress text or null.

**Approval**: id, task, machine, kind (command | network | path | terminal | trust), risk (low | medium | high), title, command, cwd, reason, created, expires, state (open | approved | denied | expired), options[], resolved_by.

**Notification**: id, kind (needs_you | ready | failed | machine | warning), task, title, at, read, action.

**Also needed**: repo {name, default_branch, head, access, installed, token_policy}; storage {provider, bucket, region, used_gb, quota_gb, retention_days, status}; costs {today, week, month, by_machine, by_agent, daily_last_7, caps}; audit[] {t, who, what}; user {email, passkeys[]}.

## 5. Sample dataset (valid JSON, paste as the prototype's seed)

Covers 3 machines (online/direct, sleeping/relay, online with a live remote terminal), 8 tasks (working, in_review, needs_input, done-with-files, queued-by-ownership, failed-by-budget, paused-asleep, stopped), 20 messages (chat, a2a, system, event), git history, PRs, artifacts, approvals, notifications, costs, audit. Cross-checks: today's 2.09 = per machine 0.60 + 1.11 + 0.38; per agent 1.49 + 0.60. Clock "now" = 2026-11-26T14:32Z. Note t-205 is queued because src/export/** is owned by t-202, and office-pc's Codex login is expired (so t-207 uses Claude Code).

```json
{
 "now": "2026-11-26T14:32:00Z",
 "user": {
  "email": "you@example.com",
  "passkeys": [
   {
    "id": "pk1",
    "name": "MacBook Air (Touch ID)",
    "added": "2026-11-02"
   },
   {
    "id": "pk2",
    "name": "iPhone",
    "added": "2026-11-02"
   }
  ]
 },
 "repo": {
  "name": "acme/shop-app",
  "default_branch": "main",
  "head": "e7f8a90",
  "access": "read code, create branches mesh/*, open pull requests",
  "installed": "2026-11-02",
  "token_policy": "per task, expires in 15 min"
 },
 "storage": {
  "provider": "S3-compatible bucket",
  "bucket": "acme-mesh-files",
  "region": "eu-central-1",
  "used_gb": 4.7,
  "quota_gb": 50,
  "retention_days": 90,
  "status": "ok"
 },
 "machines": [
  {
   "id": "mac",
   "name": "macbook-air",
   "kind": "Mac",
   "where": "Home",
   "os": "macOS 15.1",
   "arch": "arm64",
   "status": "online",
   "conn": "direct",
   "last_seen": "2026-11-26T14:32:00Z",
   "agent_ver": "mesh 0.4.2",
   "update": "up_to_date",
   "slots": 2,
   "running": 2,
   "cpu": 71,
   "mem": 58,
   "disk_free_gb": 212,
   "sandbox": "Sandboxed",
   "hosts_concierge": true,
   "always_on": false,
   "stay_awake_during_tasks": true,
   "start_at_login": true,
   "accepting_tasks": true,
   "remote_access": false,
   "labels": [
    "macos",
    "xcode",
    "home"
   ],
   "agents": [
    {
     "name": "Claude Code",
     "ver": "2.4.1",
     "login": "signed_in",
     "expires": "2026-12-17",
     "mode": "subscription"
    },
    {
     "name": "Codex",
     "ver": "0.9.3",
     "login": "signed_in",
     "expires": "auto",
     "mode": "subscription"
    }
   ],
   "paired": "2026-11-02",
   "cert_expires": "2026-11-27T09:00:00Z",
   "hold_reason": "Staying awake: t-201 running"
  },
  {
   "id": "win",
   "name": "office-pc",
   "kind": "PC",
   "where": "Office",
   "os": "Windows 11 + WSL2",
   "arch": "x64",
   "status": "sleeping",
   "conn": "relay",
   "last_seen": "2026-11-26T13:58:00Z",
   "agent_ver": "mesh 0.4.2",
   "update": "up_to_date",
   "slots": 2,
   "running": 0,
   "paused_tasks": 1,
   "cpu": 0,
   "mem": 0,
   "disk_free_gb": 88,
   "sandbox": "Sandboxed (WSL2)",
   "hosts_concierge": false,
   "always_on": false,
   "stay_awake_during_tasks": true,
   "start_at_login": true,
   "accepting_tasks": true,
   "remote_access": false,
   "labels": [
    "windows",
    "wsl2",
    "office",
    "vpn=corp"
   ],
   "agents": [
    {
     "name": "Claude Code",
     "ver": "2.4.1",
     "login": "signed_in",
     "expires": "2026-12-17",
     "mode": "subscription"
    },
    {
     "name": "Codex",
     "ver": "0.9.3",
     "login": "expired",
     "expires": "2026-11-24",
     "mode": "subscription"
    }
   ],
   "paired": "2026-11-03",
   "cert_expires": "2026-11-26T22:10:00Z",
   "hold_reason": null
  },
  {
   "id": "srv",
   "name": "home-server",
   "kind": "Server",
   "where": "Home",
   "os": "Ubuntu 24.04",
   "arch": "x64",
   "status": "online",
   "conn": "direct",
   "last_seen": "2026-11-26T14:32:00Z",
   "agent_ver": "mesh 0.4.1",
   "update": "available:0.4.2 (waits for idle)",
   "slots": 3,
   "running": 1,
   "cpu": 34,
   "mem": 41,
   "disk_free_gb": 640,
   "sandbox": "Sandboxed",
   "hosts_concierge": false,
   "always_on": true,
   "stay_awake_during_tasks": false,
   "start_at_login": true,
   "accepting_tasks": true,
   "remote_access": true,
   "remote_session": {
    "user": "you",
    "started": "2026-11-26T14:20:00Z",
    "expires": "2026-11-26T14:35:00Z",
    "recorded": true
   },
   "labels": [
    "linux",
    "always-on",
    "home",
    "gpu=none"
   ],
   "agents": [
    {
     "name": "Claude Code",
     "ver": "2.4.1",
     "login": "signed_in",
     "expires": "2026-12-05",
     "mode": "subscription"
    }
   ],
   "paired": "2026-11-04",
   "cert_expires": "2026-11-27T05:00:00Z",
   "hold_reason": null
  }
 ],
 "tasks": [
  {
   "id": "t-201",
   "title": "Render PDF previews of the sample invoices",
   "status": "working",
   "machine": "mac",
   "agent": "Codex",
   "why_machine": "Sample files and the renderer are on macbook-air",
   "created": "2026-11-26T13:40:00Z",
   "started": "2026-11-26T13:41:00Z",
   "updated": "2026-11-26T14:31:00Z",
   "goal": "Render each sample invoice to PDF and PNG and attach them as artifacts.",
   "owned_paths": [
    "tools/preview/**"
   ],
   "readonly_paths": [
    "docs/samples/**"
   ],
   "accept_cmd": "mesh verify previews --count 12",
   "budget": {
    "tokens": 60000,
    "minutes": 10,
    "review_rounds": 1
   },
   "used": {
    "tokens": 41200,
    "minutes": 7,
    "review_rounds": 0
   },
   "cost_usd": 0.38,
   "progress_pct": 68,
   "current_step": "Rendered 8 of 12 sample invoices",
   "branch": "mesh/t-201-previews",
   "pr": null,
   "verify": null,
   "artifact_ids": [],
   "approval_ids": [],
   "blocked_by": null
  },
  {
   "id": "t-202",
   "title": "Fix the invoice export test on Windows",
   "status": "in_review",
   "machine": "win",
   "agent": "Claude Code",
   "why_machine": "Test fails only on Windows",
   "created": "2026-11-26T09:05:00Z",
   "started": "2026-11-26T09:06:00Z",
   "updated": "2026-11-26T13:20:00Z",
   "goal": "The invoice export test fails on Windows. Find the cause and fix it without changing the export format.",
   "owned_paths": [
    "src/export/**",
    "tests/export/**"
   ],
   "readonly_paths": [
    "src/shared/**"
   ],
   "accept_cmd": "npm test -- export",
   "budget": {
    "tokens": 150000,
    "minutes": 20,
    "review_rounds": 2
   },
   "used": {
    "tokens": 118400,
    "minutes": 14,
    "review_rounds": 1
   },
   "cost_usd": 0.84,
   "progress_pct": 100,
   "current_step": "Pull request #134 opened",
   "branch": "mesh/t-202-invoice-export",
   "pr": 134,
   "verify": {
    "ok": true,
    "summary": "24 passed",
    "ran_at": "2026-11-26T13:18:00Z"
   },
   "artifact_ids": [],
   "approval_ids": [
    "ap-2"
   ],
   "blocked_by": null
  },
  {
   "id": "t-203",
   "title": "Upgrade vitest to v3 and fix config",
   "status": "needs_input",
   "machine": "srv",
   "agent": "Claude Code",
   "why_machine": "Always on, no one else needs it",
   "created": "2026-11-26T14:02:00Z",
   "started": "2026-11-26T14:03:00Z",
   "updated": "2026-11-26T14:29:00Z",
   "goal": "Upgrade vitest to v3 without changing test behavior.",
   "owned_paths": [
    "package.json",
    "vitest.config.ts"
   ],
   "readonly_paths": [
    "src/**",
    "tests/**"
   ],
   "accept_cmd": "npm test",
   "budget": {
    "tokens": 80000,
    "minutes": 15,
    "review_rounds": 1
   },
   "used": {
    "tokens": 22100,
    "minutes": 6,
    "review_rounds": 0
   },
   "cost_usd": 0.19,
   "progress_pct": 40,
   "current_step": "Waiting for your approval to run npm install",
   "branch": "mesh/t-203-vitest-3",
   "pr": null,
   "verify": null,
   "artifact_ids": [],
   "approval_ids": [
    "ap-1"
   ],
   "blocked_by": "ap-1"
  },
  {
   "id": "t-204",
   "title": "Generate thumbnails for the product catalog",
   "status": "done",
   "machine": "mac",
   "agent": "Codex",
   "why_machine": "Image tools installed on macbook-air",
   "created": "2026-11-25T16:10:00Z",
   "started": "2026-11-25T16:11:00Z",
   "updated": "2026-11-25T16:40:00Z",
   "goal": "Create 400px thumbnails for 240 catalog images.",
   "owned_paths": [
    "tools/thumbs/**"
   ],
   "readonly_paths": [
    "docs/catalog/**"
   ],
   "accept_cmd": "mesh verify thumbs --count 240",
   "budget": {
    "tokens": 40000,
    "minutes": 15,
    "review_rounds": 0
   },
   "used": {
    "tokens": 18900,
    "minutes": 12,
    "review_rounds": 0
   },
   "cost_usd": 0.21,
   "progress_pct": 100,
   "current_step": "Files saved, no pull request needed",
   "branch": null,
   "pr": null,
   "verify": {
    "ok": true,
    "summary": "240 of 240 files, none empty",
    "ran_at": "2026-11-25T16:38:00Z"
   },
   "artifact_ids": [
    "ar-1",
    "ar-2"
   ],
   "approval_ids": [],
   "blocked_by": null
  },
  {
   "id": "t-205",
   "title": "Use UTC in all report dates",
   "status": "queued",
   "machine": "win",
   "agent": "Claude Code",
   "why_machine": "Same Windows environment as t-202",
   "created": "2026-11-26T14:10:00Z",
   "started": null,
   "updated": "2026-11-26T14:10:00Z",
   "goal": "Make every report format dates in UTC.",
   "owned_paths": [
    "src/export/**",
    "src/reports/**"
   ],
   "readonly_paths": [],
   "accept_cmd": "npm test",
   "budget": {
    "tokens": 100000,
    "minutes": 20,
    "review_rounds": 2
   },
   "used": {
    "tokens": 0,
    "minutes": 0,
    "review_rounds": 0
   },
   "cost_usd": 0,
   "progress_pct": 0,
   "current_step": "Waiting: src/export/** is owned by t-202",
   "branch": "mesh/t-205-utc-reports",
   "pr": null,
   "verify": null,
   "artifact_ids": [],
   "approval_ids": [],
   "blocked_by": "t-202"
  },
  {
   "id": "t-206",
   "title": "Update the Stripe SDK to v17",
   "status": "failed",
   "machine": "srv",
   "agent": "Claude Code",
   "why_machine": "Always on",
   "created": "2026-11-25T11:00:00Z",
   "started": "2026-11-25T11:01:00Z",
   "updated": "2026-11-25T11:52:00Z",
   "goal": "Upgrade the Stripe SDK and adapt call sites.",
   "owned_paths": [
    "src/billing/**",
    "package.json"
   ],
   "readonly_paths": [
    "tests/**"
   ],
   "accept_cmd": "npm test -- billing",
   "budget": {
    "tokens": 120000,
    "minutes": 25,
    "review_rounds": 2
   },
   "used": {
    "tokens": 120000,
    "minutes": 25,
    "review_rounds": 2
   },
   "cost_usd": 1.12,
   "progress_pct": 85,
   "current_step": "Stopped: token budget reached with 3 tests still failing",
   "branch": "mesh/t-206-stripe-17",
   "pr": null,
   "verify": {
    "ok": false,
    "summary": "3 failed, 41 passed",
    "ran_at": "2026-11-25T11:50:00Z"
   },
   "artifact_ids": [],
   "approval_ids": [],
   "blocked_by": null,
   "failure": {
    "code": "budget_exhausted",
    "message": "The task used its whole token budget and the check still fails.",
    "options": [
     "Retry with a bigger budget",
     "Open the branch as a draft pull request",
     "Discard the branch"
    ]
   }
  },
  {
   "id": "t-207",
   "title": "Add a dark mode toggle to settings",
   "status": "paused",
   "machine": "win",
   "agent": "Claude Code",
   "why_machine": "UI work, Windows browser available",
   "created": "2026-11-26T13:30:00Z",
   "started": "2026-11-26T13:31:00Z",
   "updated": "2026-11-26T13:58:00Z",
   "goal": "Add a dark mode toggle that is remembered per user.",
   "owned_paths": [
    "src/ui/settings/**"
   ],
   "readonly_paths": [
    "src/ui/theme/**"
   ],
   "accept_cmd": "npm test -- ui",
   "budget": {
    "tokens": 90000,
    "minutes": 20,
    "review_rounds": 1
   },
   "used": {
    "tokens": 30400,
    "minutes": 9,
    "review_rounds": 0
   },
   "cost_usd": 0.27,
   "progress_pct": 45,
   "current_step": "Paused: office-pc went to sleep. Resumes when it wakes",
   "branch": "mesh/t-207-dark-mode",
   "pr": null,
   "verify": null,
   "artifact_ids": [],
   "approval_ids": [],
   "blocked_by": "machine:win"
  },
  {
   "id": "t-208",
   "title": "Refactor the auth middleware",
   "status": "stopped",
   "machine": "srv",
   "agent": "Claude Code",
   "why_machine": "Always on",
   "created": "2026-11-24T10:00:00Z",
   "started": "2026-11-24T10:01:00Z",
   "updated": "2026-11-24T10:22:00Z",
   "goal": "Split the auth middleware into smaller functions.",
   "owned_paths": [
    "src/auth/**"
   ],
   "readonly_paths": [],
   "accept_cmd": "npm test -- auth",
   "budget": {
    "tokens": 100000,
    "minutes": 20,
    "review_rounds": 1
   },
   "used": {
    "tokens": 37000,
    "minutes": 21,
    "review_rounds": 0
   },
   "cost_usd": 0.33,
   "progress_pct": 30,
   "current_step": "Stopped by you after 21 min",
   "branch": "mesh/t-208-auth-split",
   "pr": null,
   "verify": null,
   "artifact_ids": [],
   "approval_ids": [],
   "blocked_by": null,
   "stopped_by": "you",
   "stop_reason": "Scope too wide, will split into two tasks"
  }
 ],
 "approvals": [
  {
   "id": "ap-1",
   "task": "t-203",
   "machine": "srv",
   "kind": "command",
   "risk": "medium",
   "title": "Add a development dependency",
   "command": "npm install --save-dev vitest@3.0.2",
   "cwd": "~/mesh/work/t-203",
   "reason": "The upgrade needs the new package.",
   "created": "2026-11-26T14:29:00Z",
   "expires": "2026-11-26T15:29:00Z",
   "state": "open",
   "options": [
    "Approve once",
    "Approve for this task",
    "Deny"
   ],
   "resolved_by": null
  },
  {
   "id": "ap-2",
   "task": "t-202",
   "machine": "win",
   "kind": "command",
   "risk": "medium",
   "title": "Add a development dependency",
   "command": "npm install --save-dev tz-mock@2.1.0",
   "cwd": "~/mesh/work/t-202",
   "reason": "Needed to fake the time zone in a regression test.",
   "created": "2026-11-26T11:40:00Z",
   "expires": "2026-11-26T12:40:00Z",
   "state": "approved",
   "options": [],
   "resolved_by": "you on iPhone at 2026-11-26T11:44:00Z"
  }
 ],
 "artifacts": [
  {
   "id": "ar-1",
   "task": "t-204",
   "path": "thumbs/catalog-0001-0240.zip",
   "size_mb": 38.2,
   "hash": "b41e90c7",
   "type": "zip",
   "sealed": true,
   "stored_at": "2026-11-25T16:39:00Z",
   "version": 1,
   "git_ref": null
  },
  {
   "id": "ar-2",
   "task": "t-204",
   "path": "thumbs/manifest.json",
   "size_mb": 0.04,
   "hash": "0a7c33de",
   "type": "json",
   "sealed": true,
   "stored_at": "2026-11-25T16:39:00Z",
   "version": 1,
   "git_ref": null
  },
  {
   "id": "ar-3",
   "task": "t-190",
   "path": "previews/invoice-001.png",
   "size_mb": 3.1,
   "hash": "9f2c41ab",
   "type": "png",
   "sealed": true,
   "stored_at": "2026-11-20T10:12:00Z",
   "version": 1,
   "git_ref": "PR #118"
  },
  {
   "id": "ar-4",
   "task": "t-190",
   "path": "previews/invoices-bundle.pdf",
   "size_mb": 54,
   "hash": "7d3f5c88",
   "type": "pdf",
   "sealed": true,
   "stored_at": "2026-11-20T10:12:00Z",
   "version": 1,
   "git_ref": "PR #118"
  },
  {
   "id": "ar-5",
   "task": "t-201",
   "path": "previews/invoice-001.png",
   "size_mb": 3.1,
   "hash": "9f2c41ab",
   "type": "png",
   "sealed": false,
   "stored_at": null,
   "version": null,
   "git_ref": null,
   "upload": "uploading 8 of 12 files, 24.6 MB"
  }
 ],
 "notifications": [
  {
   "id": "n1",
   "kind": "needs_you",
   "task": "t-203",
   "title": "Approval needed on home-server",
   "at": "2026-11-26T14:29:00Z",
   "read": false,
   "action": "Open approval"
  },
  {
   "id": "n2",
   "kind": "ready",
   "task": "t-202",
   "title": "Pull request #134 is ready to review",
   "at": "2026-11-26T13:20:00Z",
   "read": false,
   "action": "Review"
  },
  {
   "id": "n3",
   "kind": "machine",
   "task": null,
   "title": "office-pc went to sleep. 1 task paused",
   "at": "2026-11-26T13:58:00Z",
   "read": true,
   "action": "Open machine"
  },
  {
   "id": "n4",
   "kind": "warning",
   "task": null,
   "title": "Codex login expired on office-pc",
   "at": "2026-11-24T08:00:00Z",
   "read": false,
   "action": "How to sign in again"
  },
  {
   "id": "n5",
   "kind": "failed",
   "task": "t-206",
   "title": "Update the Stripe SDK to v17 failed (budget reached)",
   "at": "2026-11-25T11:52:00Z",
   "read": true,
   "action": "Choose what to do"
  }
 ],
 "messages": [
  {
   "id": 1,
   "t": "2026-11-26T08:58:00Z",
   "kind": "user",
   "from": "you",
   "to": "Concierge",
   "x": "Fix the invoice export test on my office PC. It only fails on Windows."
  },
  {
   "id": 2,
   "t": "2026-11-26T08:58:20Z",
   "kind": "agent",
   "from": "Concierge",
   "to": "you",
   "x": "I can do that on office-pc. I will limit changes to src/export and tests/export. Budget 150k tokens, 20 minutes. Approve?",
   "plan": [
    "t-202"
   ]
  },
  {
   "id": 3,
   "t": "2026-11-26T09:05:00Z",
   "kind": "user",
   "from": "you",
   "to": "Concierge",
   "x": "Approve."
  },
  {
   "id": 4,
   "t": "2026-11-26T09:05:30Z",
   "kind": "a2a",
   "from": "Concierge",
   "to": "office-pc",
   "x": "Start t-202. Only change src/export/** and tests/export/**. Done when npm test -- export passes.",
   "task": "t-202"
  },
  {
   "id": 5,
   "t": "2026-11-26T09:21:00Z",
   "kind": "a2a",
   "from": "office-pc",
   "to": "Concierge",
   "x": "Question: should exported dates use UTC or local time?",
   "task": "t-202"
  },
  {
   "id": 6,
   "t": "2026-11-26T09:21:40Z",
   "kind": "a2a",
   "from": "Concierge",
   "to": "office-pc",
   "x": "Use UTC. Source: AGENTS.md line 14. Decision logged.",
   "task": "t-202"
  },
  {
   "id": 7,
   "t": "2026-11-26T11:40:00Z",
   "kind": "system",
   "from": "office-pc",
   "to": "you",
   "x": "Approval requested: npm install --save-dev tz-mock@2.1.0",
   "task": "t-202"
  },
  {
   "id": 8,
   "t": "2026-11-26T11:44:00Z",
   "kind": "system",
   "from": "you",
   "to": "office-pc",
   "x": "Approved on iPhone",
   "task": "t-202"
  },
  {
   "id": 9,
   "t": "2026-11-26T13:20:00Z",
   "kind": "a2a",
   "from": "office-pc",
   "to": "Concierge",
   "x": "Done: 24 tests pass. Pull request #134 is open.",
   "task": "t-202"
  },
  {
   "id": 10,
   "t": "2026-11-26T13:20:20Z",
   "kind": "agent",
   "from": "Concierge",
   "to": "you",
   "x": "t-202 is ready to review: tests pass and pull request #134 is open. It changes 2 files.",
   "task": "t-202"
  },
  {
   "id": 11,
   "t": "2026-11-26T13:38:00Z",
   "kind": "user",
   "from": "you",
   "to": "Concierge",
   "x": "Also render PDF previews of the sample invoices, and add a dark mode toggle to settings."
  },
  {
   "id": 12,
   "t": "2026-11-26T13:39:00Z",
   "kind": "agent",
   "from": "Concierge",
   "to": "you",
   "x": "Two tasks, different files, so they can run at once. Previews on macbook-air (the samples are there). Dark mode on office-pc.",
   "plan": [
    "t-201",
    "t-207"
   ]
  },
  {
   "id": 13,
   "t": "2026-11-26T13:40:00Z",
   "kind": "user",
   "from": "you",
   "to": "Concierge",
   "x": "Go."
  },
  {
   "id": 14,
   "t": "2026-11-26T13:58:00Z",
   "kind": "event",
   "from": "system",
   "to": "you",
   "x": "office-pc went to sleep. t-207 is paused and will resume when it wakes."
  },
  {
   "id": 15,
   "t": "2026-11-26T14:03:00Z",
   "kind": "a2a",
   "from": "Concierge",
   "to": "home-server",
   "x": "Start t-203: upgrade vitest to v3. Only change package.json and vitest.config.ts.",
   "task": "t-203"
  },
  {
   "id": 16,
   "t": "2026-11-26T14:10:00Z",
   "kind": "agent",
   "from": "Concierge",
   "to": "you",
   "x": "I queued t-205 (UTC in all reports). It touches src/export, which t-202 owns, so it waits until you merge #134.",
   "task": "t-205"
  },
  {
   "id": 17,
   "t": "2026-11-26T14:20:00Z",
   "kind": "a2a",
   "from": "home-server",
   "to": "macbook-air",
   "x": "Do you have the sample invoices? t-203 needs to know the test fixtures path.",
   "task": "t-203"
  },
  {
   "id": 18,
   "t": "2026-11-26T14:20:30Z",
   "kind": "a2a",
   "from": "macbook-air",
   "to": "home-server",
   "x": "Fixtures are in docs/samples/. They are in Git, so your checkout has them.",
   "task": "t-201"
  },
  {
   "id": 19,
   "t": "2026-11-26T14:29:00Z",
   "kind": "system",
   "from": "home-server",
   "to": "you",
   "x": "Approval requested: npm install --save-dev vitest@3.0.2",
   "task": "t-203"
  },
  {
   "id": 20,
   "t": "2026-11-26T14:30:00Z",
   "kind": "agent",
   "from": "Concierge",
   "to": "you",
   "x": "t-203 is waiting for your approval on home-server. Today so far: $2.09 across 6 tasks.",
   "task": "t-203"
  }
 ],
 "git": {
  "commits": [
   {
    "sha": "e7f8a90",
    "branch": "main",
    "msg": "Merge PR #133: Add CSV export for invoices",
    "author": "you",
    "task": "t-199",
    "at": "2026-11-26T08:30:00Z"
   },
   {
    "sha": "c3d4e5f",
    "branch": "main",
    "msg": "Merge PR #131: Fix pagination on orders page",
    "author": "you",
    "task": "t-196",
    "at": "2026-11-25T17:05:00Z"
   },
   {
    "sha": "9a8b7c6",
    "branch": "main",
    "msg": "Merge PR #128: Fix date rounding in invoice totals",
    "author": "you",
    "task": "t-193",
    "at": "2026-11-24T12:40:00Z"
   },
   {
    "sha": "5d6e7f8",
    "branch": "mesh/t-202-invoice-export",
    "msg": "Format export dates in UTC and add regression test",
    "author": "mesh-bot (t-202, Claude Code)",
    "task": "t-202",
    "at": "2026-11-26T13:18:00Z"
   },
   {
    "sha": "1f2a3b4",
    "branch": "mesh/t-202-invoice-export",
    "msg": "Read tests, reproduce failure",
    "author": "mesh-bot (t-202, Claude Code)",
    "task": "t-202",
    "at": "2026-11-26T09:40:00Z"
   },
   {
    "sha": "7b8c9d0",
    "branch": "mesh/t-201-previews",
    "msg": "Add preview renderer script",
    "author": "mesh-bot (t-201, Codex)",
    "task": "t-201",
    "at": "2026-11-26T14:05:00Z"
   },
   {
    "sha": "2e3f4a5",
    "branch": "mesh/t-206-stripe-17",
    "msg": "Bump stripe to 17.0.0 and fix 12 call sites",
    "author": "mesh-bot (t-206, Claude Code)",
    "task": "t-206",
    "at": "2026-11-25T11:40:00Z"
   }
  ],
  "branches": [
   {
    "name": "main",
    "ahead": 0,
    "behind": 0
   },
   {
    "name": "mesh/t-202-invoice-export",
    "ahead": 2,
    "behind": 1,
    "task": "t-202",
    "pr": 134,
    "checks": "passing",
    "mergeable": true
   },
   {
    "name": "mesh/t-201-previews",
    "ahead": 1,
    "behind": 1,
    "task": "t-201",
    "pr": null,
    "checks": "none"
   },
   {
    "name": "mesh/t-203-vitest-3",
    "ahead": 0,
    "behind": 1,
    "task": "t-203",
    "pr": null,
    "checks": "none"
   },
   {
    "name": "mesh/t-206-stripe-17",
    "ahead": 3,
    "behind": 3,
    "task": "t-206",
    "pr": null,
    "checks": "failing",
    "note": "kept, task failed"
   },
   {
    "name": "mesh/t-207-dark-mode",
    "ahead": 1,
    "behind": 1,
    "task": "t-207",
    "pr": null,
    "checks": "none"
   }
  ],
  "prs": [
   {
    "number": 134,
    "title": "Fix the invoice export test on Windows",
    "branch": "mesh/t-202-invoice-export",
    "task": "t-202",
    "state": "open",
    "files_changed": 2,
    "additions": 9,
    "deletions": 1,
    "checks": "passing",
    "description_block": "mesh:task=t-202 agent=claude-code machine=office-pc artifacts=none verify=npm test -- export:24 passed",
    "opened": "2026-11-26T13:20:00Z"
   },
   {
    "number": 133,
    "title": "Add CSV export for invoices",
    "branch": "mesh/t-199-csv-export",
    "task": "t-199",
    "state": "merged",
    "files_changed": 4,
    "additions": 88,
    "deletions": 3,
    "checks": "passing",
    "opened": "2026-11-25T19:00:00Z",
    "merged": "2026-11-26T08:30:00Z"
   }
  ]
 },
 "costs": {
  "currency": "USD",
  "note": "Estimate reported by each agent. Subscriptions are not billed per token.",
  "today": {
   "total": 2.09,
   "tokens": 267000,
   "tasks": 6
  },
  "week": {
   "total": 9.8,
   "tokens": 1210000,
   "tasks": 31
  },
  "month": {
   "total": 38.4,
   "tokens": 5100000,
   "tasks": 118
  },
  "by_machine_today": {
   "macbook-air": 0.60,
   "office-pc": 1.11,
   "home-server": 0.38
  },
  "by_agent_today": {
   "Claude Code": 1.49,
   "Codex": 0.6
  },
  "daily_last_7": [
   {
    "d": "11-20",
    "usd": 4.1
   },
   {
    "d": "11-21",
    "usd": 0.9
   },
   {
    "d": "11-22",
    "usd": 0.0
   },
   {
    "d": "11-23",
    "usd": 1.35
   },
   {
    "d": "11-24",
    "usd": 1.51
   },
   {
    "d": "11-25",
    "usd": 1.65
   },
   {
    "d": "11-26",
    "usd": 2.09
   }
  ],
  "caps": {
   "per_task_default": {
    "tokens": 100000,
    "minutes": 20
   },
   "daily_usd": 10,
   "kill_switch": "off"
  }
 },
 "audit": [
  {
   "t": "2026-11-26T14:20:00Z",
   "who": "you",
   "what": "Opened remote terminal on home-server (15 min, recorded)"
  },
  {
   "t": "2026-11-26T11:44:00Z",
   "who": "you",
   "what": "Approved npm install tz-mock on t-202 (iPhone)"
  },
  {
   "t": "2026-11-25T11:52:00Z",
   "who": "system",
   "what": "Stopped t-206: token budget reached"
  },
  {
   "t": "2026-11-24T10:22:00Z",
   "who": "you",
   "what": "Stopped t-208"
  },
  {
   "t": "2026-11-04T09:00:00Z",
   "who": "you",
   "what": "Paired home-server (code confirmed on both sides)"
  },
  {
   "t": "2026-11-02T09:10:00Z",
   "who": "you",
   "what": "Connected GitHub: acme/shop-app only"
  }
 ]
}
```
