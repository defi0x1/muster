# Benchmark: how shipped products present multi-agent coding work

Researched 2026-11-26 via official docs/product pages. Legend: [F] = fetched and stated by the source URL given; [B] = background knowledge, NOT verified in this pass (treat as hypothesis); [GAP] = source did not say. Many marketing pages (Conductor, Cursor, Devin, Railway, Render, Vercel) do not document visuals; colors/density are mostly [B] or [GAP]. Do not cite [B] items as fact.

## 1. Per-product findings

### Conductor (Mac, parallel Claude Code/Codex/Cursor/OpenCode)
- IA: Left sidebar of workspaces (one per branch/worktree), History pane for archived ones; main chat; Diff Viewer; Checks tab. [F] https://www.conductor.build/docs/concepts/workflow ; https://www.conductor.build/docs/
- Unit of work = "workspace, branch, files, terminal, diff, review path". [F] https://www.conductor.build/docs/
- Create workspace: Cmd+Shift+N, source = branch / PR / GitHub issue / Linear issue. Cmd+Shift+D diff viewer. Cmd+Shift+P create PR. Cmd+N new workspace (parallel-agents page). [F] https://www.conductor.build/docs/concepts/workflow ; https://www.conductor.build/docs/concepts/parallel-agents
- Review: inline comments on diff lines become composer attachments sent back to the agent; "Review" action runs an agent review; unified diff + per-commit filter. [F] https://www.conductor.build/docs/reference/diff-viewer
- Ship: "Create PR" is a recommended next action as workspace nears merge; Checks tab shows git status, CI, deployments, comments, todos; unresolved todos/failed checks block/discourage merge. [F] diff-viewer + https://www.conductor.build/docs/reference/checks
- Archive finished workspaces "to keep the sidebar focused"; restoring keeps chat history. [F] workflow page
- Status colors, sidebar badges: [GAP] (docs silent).

### Orca (orca.dev)
- Left sidebar Projects tree grouped host (e.g. "Local Mac", "mac-mini.local") then repo; each row shows branch, model, elapsed ("12m"). Tabs under list with count. Chat and terminal share one pane, switchable; panes split (agents, terminals, browsers, diffs). File tree with "M" badges. Top bar "Full access" permission label + model selector. [F] https://orca.dev/?__orca_moved=1&
- "Bots" nav area with header counters "1 needs you - 2 working". Activity lines: "Working...", "Working for 12s", "Worked for 2m 14s". Completion message "Both workers are done. Open the PR?" [F] same
- One shortcut to jump to any workspace/tab across all repos and hosts (key unnamed). Dictation shortcut shown as Cmd+E. [F] same
- Inline diff comments sent back to agent. Coordinator agent spawns workers; shown as "Task from coordinator". [F] same
- Mobile companion app pairs with desktop and notifies when an agent needs input. [F] same
- Usage meters: % with reset time. [F] same

### Claude Code on the web / mobile / Remote Control
- Sessions listed in sidebar at claude.ai/code; archive/delete via hover ... menu; Archived tab at /code/sessions. [F] https://code.claude.com/docs/en/claude-code-on-the-web
- Start: repo selector + branch + permission mode (Auto / Accept edits / Plan; no Manual in cloud) + prompt box; Enter submits; "each task gets its own session and branch". Prefill via URL ?prompt=&repositories=. [F] https://code.claude.com/docs/en/web-quickstart
- Live: queued messages can be retracted with an X; CLI shows a live setup checklist (cloning, setup script) while the container provisions. [F] claude-code-on-the-web
- Session rail beside chat with cards: Changes (+42 -18, PR CI status), Context (%), Environment, Background tasks. Click counts to open diff. [F] https://code.claude.com/docs/en/desktop ; web page
- Diff: hover line, click "+" to comment, Enter queues; comments bundle with next message; "Compare against" any branch. Create PR button (right-click for draft PR). Session stays live after PR; Auto-fix toggle watches CI and review comments; asks you when a comment is ambiguous. [F] https://code.claude.com/docs/en/web-quickstart ; claude-code-on-the-web
- Asking: if Claude asks a question and the session idles, you can still answer later until the environment expires; then reopen provisions a fresh VM, history restored, running shell commands not. [F] claude-code-on-the-web
- Desktop: Cmd+N new session, Ctrl+Tab switch, Cmd+Shift+D diff, Cmd+/ list shortcuts, Esc stop, Cmd+; side chat, Cmd+Shift+M permission mode, split view via Option+click, transcript modes Normal (tool calls collapsed) / Thinking / Verbose (Ctrl+O cycles). Panes: chat, diff, browser, terminal, file, plan, tasks, subagent. OS notification when a session finishes and you are not viewing it; Dispatch sessions push to phone on finish or approval. [F] https://code.claude.com/docs/en/desktop
- Permission prompts: Manual asks before each edit/command with accept/reject diff; external sites Allow once / Always allow / Deny. [F] desktop
- Remote Control: run on your own machine, drive from claude.ai/code or phone; sync across devices. [F] https://code.claude.com/docs/en/remote-control (pairing/QR details not read; large page)
- Self-hosted runners (closest analog to "worker app per machine"): environment = named group of runners created in admin UI; one "environment key" shown once; runner registers, polls outbound HTTPS only, no inbound; lease lapses ~60s without poll then session requeues; session-start UI has an environment picker mixing Anthropic-hosted and own. [F] https://code.claude.com/docs/en/self-hosted-environments
- Errors: "Session creation failed", "Your new session couldn't start. Your prompt is back in the box you sent it from." (prompt preserved), "Environment expired". [F] claude-code-on-the-web

### OpenAI Codex (cloud, app)
- Cloud composer: pick project, Cloud option, "Approve for me" setting, model selector; task keeps running while computer asleep; follow up in same chat; inspect changed files; commit or open PR. [F] https://learn.chatgpt.com/docs/cloud
- App: "Keep every chat in view"; New chat, Quick chat; Local, Worktree threads (isolated git worktree on your computer); automations run in background worktrees. [F] https://learn.chatgpt.com/docs/app ; web search summary of https://developers.openai.com/codex/app/features.md
- Review pane: git actions to stage/revert per chunk or file, inline comments + "follow-up message to make intent clear"; /review for agent findings. [F-search] https://developers.openai.com/codex/app/review.md
- Notifications: setting never / only when in background / always for turn completion; separate toggles for permission and question requests; Activity view (bell, Cmd+Option+U) with filters Work, Chat, Pinned, Scheduled and Mark all as read; sidebar surfaces chats that are unread, running, or waiting for response; floating pet shows Needs input / Blocked / Ready. [F] https://learn.chatgpt.com/docs/notifications

### GitHub Copilot coding agent / Agents panel
- Entry points: Copilot home, panel in file/issue/PR, dashboard, repo "Agents" tab; environment choice Cloud / GitHub Actions / Remote. [F] https://docs.github.com/en/copilot/concepts/agents/coding-agent/about-coding-agent
- Agents panel available from any GitHub page; Copilot home shows "Pick up where you left off" with View all; repo Agents tab "All sessions". [F] https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions
- Session overview shows progress, token usage, length; log shows reasoning and tools; commits link back to the log. Steer: type in prompt box under log, applied after current tool call. Stop session keeps pushed commits; archive only stopped sessions. [F] same
- One task = one branch = one PR. Branch protection can block; without write access session is read-only. "Watch and fix" in merge box for failed Actions and conflicts. [F] about-coding-agent
- Status vocabulary: not documented ([GAP]); only running/stopped referenced.

### Cursor (Agents Window, Cursor 3)
- All local and cloud agents in one sidebar, including those started from mobile, web, desktop, Slack, GitHub, Linear; multi-repo; run locally, worktrees, cloud, remote SSH. [F] https://cursor.com/blog/cursor-3 ; https://cursor.com/changelog/3-0
- Cloud agents attach demos/screenshots of their work to verify; hand off cloud<->local ("move to cloud to keep running while offline"). Diffs view with stage/commit/manage PR in one place. Open via Cmd+Shift+P "Agents Window". [F] cursor-3 blog
- Design Mode: Cmd+Shift+D toggle, Cmd+L adds element to chat. [F] changelog
- Agent state vocabulary, notifications: [GAP].

### Devin
- Workspace tabs Shell, IDE, Browser; open from sidebar or by clicking any progress step in a session; take over in IDE after a first draft. [F] https://docs.devin.ai/get-started/devin-intro
- API session status values: blocked, finished, initializing, paused, queued, resume_requested, stopped, suspend_requested, working; StatusDetail includes waiting_for_approval, waiting_for_user; stop reasons user_request, usage_limit_exceeded. [F] https://docs.devin.ai/sdk/reference/variables/SessionStatus.md ; search results of docs.devin.ai/sdk
- Advice: split into one session per verifiable subtask; ask for report at checkpoints. [F] https://docs.devin.ai/essential-guidelines/instructing-devin-effectively
- Session list/plan/input UI: [GAP].

### Warp (agents)
- Agent Management Panel (top-right by avatar) and Oz web "Runs" page (works on mobile). Tabs Personal / All. Row fields Source (Interactive, CLI, API, Slack/Linear, Scheduled), Status, Duration. Filters: source, day, creator, status. [F] https://docs.warp.dev/agent-platform/cloud-agents/managing-cloud-agents/
- Statuses: Working, Blocked (yellow square), Canceled (white square), Failed/Errored (red triangle), Success (check). Blocked = waiting on user input. [F] same
- Orchestration: child agents as pills above agent header with live status badge; click pill to switch, parent pill to return; parent status reflects only itself. [F] same
- Notifications: types incl. blocked/waiting on you; in-app toasts in corner fade after seconds; native OS notification when backgrounded; notification mailbox sidebar from bell icon top-right. [F-search] https://docs.warp.dev/agents/capabilities/agent-notifications.md

### Vercel
- Hierarchy Project > Deployments > Deployment Details; Project Overview shows latest production deployment with URL, commit, logs; actions Redeploy, Inspect, Assign domain, Promote to Production; Deployment Summary collapsible; Resources tab. Three environments Local/Preview/Production. [F] https://vercel.com/docs/deployments/overview
- State lifecycle QUEUED > INITIALIZING > BUILDING > READY | ERROR | CANCELED; error status shows next to deployment name, logs in details. [F-search] https://vercel.com/docs/rest-api/deployments/cancel-a-deployment ; https://vercel.com/docs/concepts/deployments/troubleshoot-a-build
- Colors (green ready, red error, amber building): [B].

### Linear
- Inbox: sidebar item, G then I; tabs Priority / Other; list; opens issue in a dedicated inbox view with editing; J/K move, U read/unread, H snooze, Backspace delete, Cmd+F search; snoozed items return; can't archive; 2000 cap. [F] https://linear.app/docs/inbox
- Status types: Backlog, Unstarted, Started, Completed, Canceled, plus Triage; triage for integration-created issues. [F-search] https://linear.app/docs/configuring-workflows
- Command menu Cmd+K, filled-circle status icons: [B].

### GitHub Actions run page
- Summary shows in-progress or one of success/failure/canceled/neutral; jobs list or graph; selecting job opens log; steps with durations; failed steps auto-expand; "Set up job"/"Complete job" system steps; line-number permalinks; log search top-right (only expanded steps); gear menu downloads log archive. [F] https://docs.github.com/en/actions/how-tos/monitor-workflows/use-workflow-run-logs
- Icons (yellow dot running, green check, red x, grey slash): [B].

### Railway / Render
- Railway: dashboard lists projects ordered by last opened; project canvas shows services; hierarchy dashboard > project > service; service tabs Variables, Backups, Metrics, Settings. [F] https://docs.railway.com/overview/the-basics
- Railway CLI statuses: SUCCESS, FAILED, CRASHED, BUILDING, DEPLOYING, INITIALIZING, WAITING, QUEUED, REMOVED, REMOVING; conceptual docs use Active; crash restarts up to 10 times then Crashed. [F-search] https://docs.railway.com/cli/deployment ; https://docs.railway.com/deployments/reference
- Render: service > Deploys page (history, live deploy, Manual Deploy dropdown, Cancel deploy), Events page, failed deploy leaves last good deploy running; only one deploy per service at a time (Wait/Override policy). [F] https://render.com/docs/deploys

## 2. Comparison table

| Product | Top-level destinations | Home/overview | Parallel work shown as | Needs-input surfacing | Diff/PR review | Status vocabulary | Local onboarding |
|---|---|---|---|---|---|---|---|
| Conductor | Workspaces sidebar, History, (Diff, Checks per workspace) | Workspace list + chat | One workspace per branch in sidebar | [GAP] | Diff viewer, inline comments to agent, Create PR, Checks tab | [GAP] | Mac app download |
| Orca | Projects tree, Bots, tabs | Sidebar tree host>repo | Rows w/ branch, model, elapsed; "1 needs you, 2 working" | Header counter + mobile push | Inline diff comments to agent | Working / Worked for / needs you | Desktop app + mobile pairing |
| Claude Code web | Session sidebar, New, Archived, Settings | Prompt box + repo/branch/mode selectors | Session list, each own branch | Question in chat, answerable later; push on phone | Changes card > diff, "+" comments, Create PR, Auto-fix | not documented | GitHub connect + Default env; runners w/ env key |
| Claude desktop | Sessions sidebar, panes | same | Split view, worktree toggle | OS notif; Manual-mode prompts | Cmd+Shift+D diff | [GAP] | install app |
| Codex | Projects/chats, Activity, Scheduled | Composer | Threads Local/Worktree/Cloud | Activity bell, Needs input/Blocked/Ready | Review pane stage/revert | unread/running/waiting | install app |
| Copilot | Home, Agents panel, repo Agents tab | "Pick up where you left off" | Session list | steering box | PR + session log | running/stopped | none (cloud) |
| Cursor | Agents Window sidebar | Sidebar of all agents | One sidebar local+cloud | [GAP] | Diffs view, screenshots/demos | [GAP] | in-app |
| Devin | Sessions, Shell/IDE/Browser tabs | Chat | Session per task | waiting_for_user/approval | IDE | working/blocked/finished... | none |
| Warp | Agent Mgmt Panel, Oz Runs | Panel list | Rows + child pills | Blocked, toast, mailbox | n/a | Working/Blocked/Canceled/Failed/Success | app |
| Vercel | Overview, Deployments, Logs, Settings | Latest prod deployment | Deployment list | n/a | Preview URL | Queued..Ready/Error/Canceled | CLI/Git |
| Linear | Inbox, My issues, views, Triage | Inbox | Lists/boards | Inbox Priority tab | n/a | 5 types + Triage | n/a |
| GH Actions | Run summary, jobs, logs | job graph | Job list/graph | n/a | n/a | in progress/success/failure/canceled/neutral | n/a |
| Railway | Dashboard, project canvas, service tabs | project cards by last opened | services on canvas | n/a | n/a | Building/Deploying/Active/Crashed... | CLI |
| Render | Services, Deploys, Events | service page | one deploy at a time | n/a | n/a | in progress/failed/canceled/waiting/skipped | n/a |

## 3. Twelve UX patterns to copy

1. **Attention counter, not a feed.** Orca header "1 needs you - 2 working"; Warp Blocked status; Codex Needs input. Fits: a person with 3 machines only wants "what needs me". HTML/CSS: a sticky top strip with pill counters computed from task states; "needs you" pill is amber and clickable to filter.
2. **One flat list of all sessions, sorted by attention then recency, each row showing source/status/duration.** Warp panel, Claude web sidebar, Cursor sidebar. HTML: `<ul>` grid rows `status-dot | title | machine chip | branch | elapsed`, 40px height.
3. **Row shows host > repo > branch + model + elapsed.** Orca. Fits: multi-machine. HTML: muted second line `mac-mini - agentics - feat/x - 12m`.
4. **Fixed small status set with icon shape + color.** Warp (check, red triangle, yellow square), Linear types. Fits: scan without reading. HTML: 6 states, SVG shapes differing by silhouette, not color alone.
5. **Compose box with repo / machine / mode chips under it; Enter submits.** Claude web, Codex composer. HTML: textarea plus a row of `<button class=chip>` that open small popovers; Cmd+Enter alt.
6. **Collapsed transcript by default with Normal/Verbose toggle.** Claude desktop (tool calls collapsed, Thinking, Verbose). HTML: `<details>` per tool call; a segmented control toggles a class on the container that opens all.
7. **Right "session rail" of cards: Changes (+42 -18, CI), Context, Machine.** Claude desktop/web. HTML: 280px aside with stacked cards; Changes card is the primary CTA ("Create PR").
8. **Inline diff comments queue and ship with the next message.** Claude web, Conductor, Orca, Codex. Fits: review without leaving the chat. HTML: click "+" in gutter, textarea, "N comments queued" chip above composer.
9. **Next-best-action button that changes with state.** Conductor ("Create PR" recommended near merge), Claude web Create PR with draft option. HTML: single primary button in rail whose label is derived from state (Review diff > Create PR > Merge when green).
10. **Failed step auto-expands, success collapsed, durations shown.** GitHub Actions. HTML: `<details open>` only for failed/running; right-aligned monospace duration.
11. **Preserve the prompt on failure; "start failed" returns text to the box.** Claude web. HTML: on error keep textarea value and show inline red banner with Retry.
12. **Machine presence from outbound polling heartbeat; offline = lease lapse, tasks requeue or show "machine offline".** Claude self-hosted runners (60s lease). Onboard with an env key shown once. HTML: machine chip dot green/grey with "last seen 12s ago"; setup panel with copyable one-line install command plus 8-char pairing code.

## 4. Eight anti-patterns

1. Hiding status behind color only (Warp relies on shape+icon; copy that). 
2. Cluttered multi-pane IDE layout for a personal tool (Claude desktop's 9 pane types, Orca's splits): too much for "simple". Use 3 columns max.
3. Notification feeds you cannot clear (Linear caps 2000 and cannot archive; Codex needs Mark all as read). Give an explicit done/dismiss.
4. Parent status that hides child failure (Warp warns parent status reflects only itself). Roll up children into the parent row.
5. Statuses undefined or inconsistent across surfaces (Railway Active vs Success; Devin has 9 API values). Keep 6.
6. Requiring a full-screen modal for approvals that blocks other tasks. Approve inline on the task and from the Home row.
7. Silent expiry: environment expires and running shell commands are lost (Claude web). Say so explicitly on the task: "Machine went offline at 14:02; task paused".
8. Letting log walls be the default view (Actions search only covers expanded steps; Copilot log). Default to summary + final result, logs on demand.

## 5. Recommended layouts

### Home (single page, 1280px reference, works at 390px)
- Typography: system sans 14px body, 12px muted metadata, mono 12px for branch/path; row height 44px; one accent color (blue) + semantic amber/green/red only for status. Light and dark via tokens.
- Left rail 220px: Brand; destinations (4): Home, Concierge (chat), Machines, Settings. Under Home nothing else. Collapses to bottom tab bar at <700px.
- Top strip (sticky, 48px): left page title; center empty; right: pills `1 needs you` (amber, clickable), `2 working` (blue), `1 offline` (grey, links to Machines); Cmd+K hint.
- Main column max 880px, centered:
  1. Concierge composer (card, top): textarea "What should get done?" (min 2 lines, grows), chip row: Repo (default the one repo), Machine (Auto | name), Mode (Plan | Accept edits). Enter = send to Concierge, Shift+Enter newline.
  2. "Needs you" section (only if non-empty): rows with amber icon, title, the question or "Approve `npm test`?" and inline buttons Approve / Deny / Reply. Answering removes the row with a 150ms collapse.
  3. "Working" section: rows with spinner dot, title, machine chip, branch, last tool-call line (muted, truncated "Editing src/auth.ts"), elapsed.
  4. "Ready for review" section: rows with PR/diff icon, title, `+42 -18`, checks dot, button "Review".
  5. "Recent" collapsed list (done/failed/canceled, last 20), Failed shows red triangle and first error line.
- Empty state (no machines): single card replacing everything: "Connect your first machine", copyable command `curl ... | sh`, then pairing code `ABCD-1234` with live "Waiting for machine..." that flips to green "mac-mini connected". Empty with machines but no tasks: composer plus 3 example prompts.
- Right of main (>=1100px): "Machines" mini-list 240px, each a chip: dot (green online / grey offline), name, running count. Click goes to machine.
- Keys: `c` focus composer, `j/k` move rows, `Enter` open, `a` approve focused, `g h` Home, Cmd+K palette (jump to task, machine, new task).

### Task detail (route /tasks/:id)
- Header bar 56px: back arrow, editable title, status pill, machine chip, branch chip (mono), elapsed, overflow menu (Stop, Archive, Open on machine). Next-best-action primary button right-aligned (Review diff, Create PR, Merge when green; derived from state).
- Body 2 columns: Transcript (fluid, max 760px) + Rail (320px, collapsible with Cmd+Shift+R; becomes tabs below 900px).
- Transcript: user message bubble; agent text; tool calls as one-line `<details>` ("Ran npm test - 12s - passed") collapsed; failed/running open with mono output max-height 240px and "show all". Thinking hidden behind a "Thinking" disclosure; mode toggle Normal / Verbose at top right (Ctrl+O). Auto-follow bottom with "Jump to latest" pill when scrolled up.
- Needs-input card pinned above the composer (not inside scroll): amber border, the question, options as buttons, free-text reply field; for command approvals show the exact command in mono with Approve once / Always for this task / Deny. Task status flips to "Needs you" and the same card appears on Home.
- Composer at bottom: textarea, queued comments chip "2 comments queued", Send; while agent works, sent messages queue and can be retracted with x.
- Rail cards (stacked): 1) Result: Changes `+42 -18`, files count, CI dot, primary button. 2) Machine: name, online dot, last seen, path. 3) Steps: compact checklist of plan/progress (done/current/pending). 4) Activity timeline timestamps (queued, started, needs input, resumed, PR opened).
- Diff view: opens as the main area replacing transcript (tab strip: Chat | Diff). Left file list 240px with +/- counts, unified diff right, "+" in gutter opens comment box, Cmd+Enter sends all comments to the agent; "Compare against" selector default base branch.
- Failure/offline states: red banner under header "Machine offline since 14:02. Task paused; it resumes when the machine reconnects" with Retry elsewhere / Cancel. Start failure keeps the prompt text.
- Keys: `Esc` stop (confirm), `Cmd+Shift+D` diff, `Cmd+Enter` send, `[`/`]` previous/next task.

### Status vocabulary (6)
Queued (grey ring), Working (blue spinner), Needs you (amber square), Ready for review (purple/blue check-in-circle), Done (green check), Failed (red triangle); plus Offline as machine-only grey dot. Always icon shape + text label.

### Notifications
Browser Notification + tab title badge `(1) Needs you` only for Needs you and Ready; Home row is the source of truth; per-type toggle (completion vs questions) like Codex.
