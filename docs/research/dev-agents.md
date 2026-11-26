# How AI coding agents look and feel (terminal flavour) - research for Concierge prototype

Confidence tags: [F] = fetched from official docs/changelog this session; [S] = from search snippets / third-party write-ups; [B] = background knowledge or inference, NOT verified this session.
Honest scope note: official docs describe behaviour and keys far better than pixels. Visual recipes marked [B] come from memory of the products' look; verify against screenshots before claiming "identical to X".
Coverage gaps (docs fetched were thin or 404): Aider confirm prompts/cost line, Gemini footer, Cline approval buttons, Goose, Cursor agent-window statuses, Warp approval UI, Devin session list, Amp tool-permission display. Those rows are [B]/[S] only.

---------------------------------------------------------------------------
## 1. Findings per product

### Claude Code (CLI) - most detailed evidence
- Interactive keys [F] https://code.claude.com/docs/en/interactive-mode : Esc interrupts (keeps work done); Ctrl+C interrupt/clear; Ctrl+O toggles transcript viewer (tool detail, timestamps, model per assistant message; expands collapsed lines like MCP "Called slack 3 times"); Ctrl+T toggles task checklist (shows up to 5 tasks); Ctrl+B backgrounds a running bash/agent; Shift+Tab cycles permission modes (default shown as "Manual", acceptEdits, plan, then bypass/auto); `!` prefix = bash mode; `@` file mention; `/` commands; messages typed while it works are queued/steer.
- Permission prompt [F] https://code.claude.com/docs/en/permissions.md : titled by tool ("Bash command"), shows description ("Run the test suite"), the literal command (`npm test`), line "This command requires approval", question "Do you want to proceed?", numbered options: Yes / Yes, and don't ask again for: <rule> / (optional) Yes, and switch to auto mode / No. Tab on an option opens an inline comment field; Enter submits. "Don't ask again" scope differs by tool (bash: permanent per repo+command; edits: until session end).
- Task list [F]: pending / in progress / complete indicators; collapsible; persists on resume.
- Agent view (`claude agents`) [F] https://code.claude.com/docs/en/agent-view.md : THE closest analogue to our parallel-agent list. Full-screen list grouped by state: Pinned, Ready for review, Needs input, Working, Completed (+ "... 6 more"). Row = icon | name (tinted by /color) | one-line summary (small model, refreshes <=15s) | age | PR label at right edge (#2048, coloured: yellow checks/review pending, green passing, purple merged, grey draft/closed). Glyphs: animated ✽ working, ✻ running/needs input (yellow), ∙ process exited, ✢ loop sleeping with countdown; colours: yellow=needs input, dim=idle, green=completed, red=failed, grey=stopped. Space opens a peek panel (full question, "waiting 3m", linked PRs); type+Enter replies in place; numbered choices (press 1-9 then Enter); Tab fills suggested reply; `s:blocked a:reviewer` filter syntax; terminal tab title "2 awaiting input - claude agents"; footer "<- 2 agents"; notifications on needs-input/completed/failed.
- Fullscreen renderer [F] https://code.claude.com/docs/en/fullscreen.md : alt-screen, input fixed at bottom, mouse click to expand collapsed tool result (call + result expand together), dim `Message from @<sender>` line for teammate/agent messages (click to expand) - directly relevant to agent-to-agent messages; sticky dim header with last prompt when scrolled up; floating "Jump to bottom - 3 new messages" button; `/focus` = quiet view (last prompt, one-line tool summaries with edit diffstats, final answer); transcript mode with less-style `/` search, `{` `}` jump between prompts.
- Status line [F] https://code.claude.com/docs/en/statusline : user script gets JSON (model, cost.total_cost_usd, context_window.used_percentage, rate_limits 5h/7d %); doc example draws a 10-char bar with ▓ ░, ANSI colours, OSC 8 links. Typical: `[Opus] ~/repo main | ▓▓▓░░░░░░░ 30% | $0.42 | 4m12s`.
- Spinner verbs [S] (https://danielmiessler.com/blog/customized-spinner-verbs-in-claude-code, claudeissues.com threads): rotating whimsical gerunds ("Pondering", "Finagling"); configurable `spinnerVerbs`. Community complaints: cute verbs blur the "done" signal; verbs should be context-aware (issues 52759, 33057). Collapsed output like "Read 3 files (ctrl+o to expand)" drew developer backlash for hiding file names (The Register, 2026-02-16) [S] - lesson: collapsed rows must still name the object.
- Glyph look (⏺ bullet before assistant text/tool name, ⎿ connector for the result line, ✻/✽ spinner star with "(esc to interrupt - 12s - 1.2k tokens)") [B] - not verified in docs but widely seen; use as inspiration only.
- Desktop/web: not fetched. [B] sessions sidebar + diff panel + PR button.

### OpenAI Codex CLI / Codex app
- TUI [F] https://learn.chatgpt.com/docs/codex/cli (redirect of developers.openai.com/codex/cli/features): bordered header box ">_ OpenAI Codex" + model + cwd; prompt glyph `›`; footer "100% context left" + "? for shortcuts"; starter slash commands (/init /status /permissions /model /review); `/review` preset picker (base branch / uncommitted / commit / custom); `codex resume` picker; "inspect commands and diffs as they appear" and steer the active turn.
- Approval overlay [S] (community/OSS write-ups, source file approval_overlay.rs; no official page): options "Yes, proceed (y)", "Yes, and don't ask again for these files (a)", "No, and tell Codex what to do differently (esc)". Single-letter accelerators shown in parentheses = the y/n/a idiom. Newer builds add "accept with rule amendment" [S].
- Codex app: not fetched [B].

### opencode
- [F] https://opencode.ai/docs/tui/ : `/` palette (/new /sessions /models /agents /undo /redo), `@src/auth.ts#20-45` file+line-range mention, `!` shell mode, leader key Ctrl+X, Ctrl+P command palette, Shift+Tab cycles agents (plan/build), tabs on by default, "Enter steers, Ctrl+X Enter queues", `/btw` side question in a dialog.
- Permissions [F] https://opencode.ai/docs/permissions/ : three replies: Allow once / Allow always (saves proposed patterns e.g. `shell: git status * -> allow`) / Reject (rejects ALL other pending requests in that session; optional feedback).
- Themes [F] https://opencode.ai/docs/themes/ : 30+ themes (tokyonight, catppuccin, gruvbox, nord, one-dark, matrix, ...), `system` theme reads terminal palette; diff token group (added/removed/context/highlight/line-number).

### Aider
- [F] https://aider.chat/docs/usage/commands.html : slash commands /add /drop /ask /architect /code /diff /undo /commit /run /test /tokens /model; prompt-toolkit, emacs/vi keys. Docs page does not show the prompt/cost line. [B]: prompt shows mode (`ask>`, `architect>`), end-of-turn line "Tokens: 4.2k sent, 311 received. Cost: $0.02 message, $0.11 session.", SEARCH/REPLACE blocks rendered as coloured diff, "Applied edit to X", auto-commit with hash, `(Y)es/(N)o/(A)ll/(S)kip all/(D)on't ask again [Yes]:` confirm prompt. The terse text confirm with default in brackets is a core part of the aesthetic.

### Amp (Sourcegraph)
- Changelog [F] https://ampcode.com/news : Agents Panel (2026-01-09, view/manage multiple agent threads), "Steer, Don't Queue" (messages reach agent mid-run), Handoff replaces compaction (new thread with context carried), command palette replaces slash commands (2025-10-28), TUI sidebar removed (2026-08-27), agents can spawn/message each other across threads (2026-07-17 "From Agent to Agent"), modes dial added then removed for a model selector (2026-11-12). Lesson: Amp deliberately removed chrome (sidebar) and moved to palette + threads.

### Cursor (3 / Agents Window, cloud agents)
- [S] https://cursor.com/changelog/3-0 and https://cursor.com/blog/cursor-3 : Agents Window (Cursor 3, 2026-04-02) lists all local, worktree, cloud, SSH agents including ones started from mobile/web/Slack/GitHub/Linear in one sidebar; 3.1 adds tiled layout. [F] https://cursor.com/changelog : cloud agents produce shareable "canvases"; voice chat with short spoken progress notes; Live Activity on iOS. Status badge details not found [gap].

### Zed agent panel
- [F] https://zed.dev/docs/ai/agent-panel : streaming with tool-use indicators; accordion bar above input lists edited files + line counts; Review Changes multibuffer with per-hunk accept/reject; threads sidebar grouped by project; token usage near profile selector, banner near limit; "Context Compacted" expandable entry; follow-mode crosshair icon. Visual: Zed UI font + monospace code, hairline borders [B].

### Windsurf (Cascade, now docs.devin.ai/desktop)
- [F] https://docs.devin.ai/desktop/cascade/cascade : Todo list shown in conversation; background planning agent; max 40 tool calls per prompt then a `continue` button; revert arrow on hover per prompt + named checkpoints; queued messages (Enter queues, Enter on empty box sends next queued, deletable).

### Warp
- [S] docs.warp.dev/agents/... : Agent Management Panel top-right tracks all agents; approval required by default; auto-approve per conversation only; Cmd+I toggles terminal/agent mode; blocks = command + output units [B]. Visuals not verified.

### Devin
- [F] https://docs.devin.ai/get-started/devin-intro : conversational chat + sidebar tools (Shell, IDE, Browser); work appears as "progress steps"; click a step to open the relevant tool; takeover at any point; Slack tagging. Draft PRs waiting for review.

### GitHub Copilot coding agent
- [F] https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions : Agents panel lists sessions; session shows progress, token usage, session length; session log shows reasoning + tools; commits co-authored with requester and link back to session log; follow-up prompts without stopping; stop keeps pushed commits; archive. [B] eyes reaction on the issue/PR then draft PR "[WIP]" with checklist body.

### Gemini CLI
- [F] https://google-gemini.github.io/gemini-cli/docs/cli/commands.html : /stats (tokens, cache savings, duration), /compress, /restore [tool_call_id] (revert files to before a tool ran), /chat save/resume, /theme, /vim with [NORMAL]/[INSERT] footer indicator, `@path`, `!cmd` and lone `!` toggles shell mode with distinct colouring + indicator, Ctrl+T toggles tool descriptions. [B] tool-confirm menu: Allow once / Allow for this session / Modify with external editor / No (esc), bordered box with a diff preview.

### Goose, Cline/Roo
- Cline [F] https://docs.cline.bot/features/auto-approve : per-category auto-approve toggles (read project files / read all / edit project / edit all / safe commands / all commands / browser / MCP / notifications), OS notification when approval needed, checkpoints. [B] Approve/Reject buttons under the tool card, task header with tokens up/down, cache, cost, context bar; Plan/Act toggle. Goose permission page 404'd; [B] modes: autonomous / manual / smart approval / chat only.

### Conductor, Orca
- Conductor [F] https://www.conductor.build/docs/ : each task = isolated workspace (branch, files, terminal, diff, review), run Claude Code/Codex/etc in parallel; review diff -> open PR -> merge -> archive workspace. Lifecycle verbs worth copying. Visual status not documented [gap].
- Orca [F] https://github.com/stablyai/orca : worktree-per-agent desktop app; "Needs you" section for agents waiting on a question; diff line annotations sent back to agent; split panes of agents/terminals/browsers/diffs; "Jump Anywhere"; Chat UI vs raw CLI toggle without losing context; mobile companion for monitoring/steering.

### Crush (Charm)
- [F] https://github.com/charmbracelet/crush : asks before tool calls by default; `--yolo`; read-only bash allowlist auto-runs (ls, pwd, git status/log); desktop notification only when terminal unfocused and tool needs permission; session picker; session signals IsBusy + AttachedClients (multiple clients on one workspace share permission queue); ctrl+p command palette, ctrl+l models; themes with live preview on navigate, Enter confirm, Esc revert; Charmtone Pantera default (purple/pink on near-black) [F name, colours B]; Bubble Tea look: rounded borders, gradient title, sidebar with files-changed +/- counts and LSP/MCP status [B].

### ui-ux-pro-max skill (critique)
- Read SKILL.md; ran search.py --domain ux. "chat tool call streaming" -> 2 hits: "Stream text token by token, no 10s spinner" (generic, correct but shallow) and "IME Composition Enter" (genuinely valuable: guard isComposing/keyCode 229, Shift+Enter newline, keep a submit button). "approval prompt" -> 0 hits. "agent progress" -> 1 generic "step indicators or progress bar" (wrong for open-ended agents: no known total, so a determinate bar lies). Verdict: the skill is tuned for consumer web/mobile (44px touch, WebP, bottom nav); useful here only for accessibility floor (contrast 4.5:1, focus rings, reduced-motion, no colour-only status) and the IME tip. Its style/palette suggestions would pull toward marketing-site polish; ignore for the transcript component.

---------------------------------------------------------------------------
## 2. Cross-product convergence (what developers now expect)
1. One-line tool rows, collapsed by default, expandable on click/Ctrl+O (Claude, Zed, Cursor, Cline).
2. Edits summarised as `path  +N -M` with a separate review surface, not inline walls of diff (Zed accordion, Claude /focus diffstats).
3. Three-way approval: once / always-for-this-pattern / deny-with-feedback; single-key accelerators (Codex y/a/esc; opencode once/always/reject; Claude Tab-to-comment).
4. Steer instead of queue: typing during a run goes to the agent (Amp, opencode, Claude).
5. Parallel agents grouped by *what needs me* (Needs input first), not by creation time (Claude agent view, Orca "Needs you").
6. Row = glyph, name, one-line live summary, age, PR chip (Claude agent view).
7. Context % and cost in a persistent footer, tokens per turn dim (Codex footer, Claude statusline, Zed, Gemini /stats).
8. Checkpoint/revert per turn (Windsurf, Gemini /restore, Claude /rewind).
9. Notifications only when it matters: needs-input, completed, failed; suppress when focused (Crush, Claude).
10. Themes follow the terminal palette (opencode `system`, Crush live preview).
11. Agent-to-agent messages are a distinct dim line with sender, collapsed (Claude "Message from @sender").

---------------------------------------------------------------------------
## 3. The 15 patterns worth copying (with visual recipes)
Monospace everywhere in transcript. 14px/1.5, ligatures off. Colour tokens: fg, dim (60% fg), faint (40%), accent, ok (green), warn (amber), err (red), add/del (green/red at 14% bg tint + full-colour text), info (cyan). Never rely on colour alone: always glyph + word.

1. Turn gutter. Left 2-char gutter holding a glyph; text starts at col 3. User: `>` accent (or `›`); assistant: `●` fg; system/agent msg: `◇` dim. No bubbles, no avatars. Turns separated by one blank line, no rules.
2. Tool-call row (collapsed): `● Read  src/auth.ts  (214 lines)                      0.3s` ; verb in bold, object in fg, meta dim, right-aligned duration dim. Group consecutive same-kind: `● Read 3 files` BUT keep names: `● Read 3 files  auth.ts, session.ts, +1` (avoid the "Read 3 files (ctrl+o)" backlash). Expanded: result lines indented under `⎿` / `└` connector, dim, max 10 lines then `… +42 lines`.
3. Shell command row: `● Bash  npm test` then `  └ 14 passed, 2 failed` (last/summary line) ; running state shows spinner glyph in place of `●` and a live tail of 3 lines in dim; exit code chip on failure: `✗ exit 1`. `$ ` prefix inside expanded view; Ctrl+B / button "move to background".
4. Diff stat row: `● Edit  src/auth.ts  +12 -3  ▇▇▇▇▇░░░` where +N in ok, -M in err, 8-cell proportional bar (green then red then dim). Expanded: unified diff, 3 lines context, line-number gutter, `+`/`-` in column 1, full-line tint bg, hunk header `@@ -40,6 +40,15 @@` in info/dim. Multi-file turn footer: `3 files changed  +48 -9  [r] review`.
5. Approval prompt (inline, blocks the turn): bordered box (1px accent-warn left bar, not a modal):
```
┌ ▲ approval · machine mbp-01 · repo agentics ───────────┐
│ Bash   npm test --workspace api                        │
│ requires approval · 2m left before task pauses         │
│                                                        │
│  [y] yes   [a] always for `npm test *`   [n] no   [tab] comment │
└────────────────────────────────────────────────────────┘
```
Keys: y/a/n/Esc, Tab opens one-line comment (Claude), arrow+Enter also works, numbered 1-3 optional. After answer the box collapses to one line `▲ approved by you (y) 14:02` or `✗ denied: "use pnpm"`. Deny always lets feedback flow to the agent. Show scope of "always" literally (the rule text). Web must also be clickable and focus-trap free.
6. Parallel-agents list (Claude agent view, adapted):
```
Needs input
  ✻ api-refactor        mbp-01   which auth lib: jose or jsonwebtoken?       1m
Ready for review
  ∙ fix-flaky-test      mbp-01   Opened PR · +42 -7                  #2048   2h
Working
  ✽ docs-sweep          studio   Editing README.md (4/9 files)              6m
```
Groups ordered Needs input > Ready for review > Working > Completed (failed/stopped fold into Completed with red/grey glyph) ; collapse overflow `… 6 more`; row = glyph | name | machine | live summary (<=15s refresh, truncate with …) | PR chip | age; Space = peek panel; filter input `s:blocked m:mbp-01`; tab/title count `(2) needs input`.
7. Plan/todo checklist: `☐ pending` dim, `◐ in progress` accent with spinner animation, `☑ done` ok + strikethrough-free dim text; header `Plan 3/7`; show max 5 rows with `… +2 more`; Ctrl+T/button toggles; pinned just above the composer, not scrolled away.
8. Streaming cursor: block `▍` (U+258D) accent, 1s steps(2) blink, appended after last token only while streaming; removed on completion (clear "done" signal - fixes the lingering-spinner complaint). prefers-reduced-motion: static `▍`/`…`.
9. Thinking/working indicator: line under last content: `✻ Thinking… (12s · ↑1.2k ↓340 tokens · esc to interrupt)`; glyph cycles `✻ ✽ ✢ ✳` at 120ms; verb is context-aware and literal (Thinking / Reading / Running tests / Waiting for approval / Waiting for mbp-01) - NOT random whimsy. Thinking content: collapsed `∴ Thought for 8s` dim, expand to italic dim text.
10. Token/cost/time footer (persistent, one dim line): `claude-sonnet · ctx ▓▓▓░░░░░░░ 31% · ↑48k ↓6k · $0.42 · 4m12s · mbp-01 · main`. Per-turn end line (dim, right-aligned): `12.4s · ↑3.1k ↓812 · $0.03`. Turn cost turns warn colour above a user threshold. Context bar 10 cells ▓/░ (Claude statusline doc).
11. Slash/@/!/ affordances in composer: placeholder `Message Concierge…  / commands  @ machine or repo  ! shell`; typing `/` opens an inline filter list above composer (name + dim description, Enter runs, click works); `@` completes machines, repos, files, tasks, with `@mbp-01`, `@agentics/src/auth.ts#20-45` line-range syntax (opencode); `!` flips composer to shell mode (prompt turns `$`, distinct tint + mode chip, Esc exits). Mode chip in composer corner (`plan` / `manual` / `auto`) cycled by Shift+Tab.
12. Steer/queue: Enter while running = steer (sent mid-run); Ctrl/Cmd+Enter = queue; queued messages show as dim `⏵ queued` rows above composer, deletable (Windsurf/opencode/Amp).
13. Error + retry: `✗ Error  rate_limited (429) · retrying 2/5 in 8s…` live countdown, `[r] retry now [esc] cancel`; permanent failure: red `✗` row with cause line and next action; never a toast that vanishes. Tool failure stays in-flow as red-glyph row, agent continues. Machine offline mid-task: warn row `◌ mbp-01 disconnected 40s · task paused · [r] resume`.
14. Session list: Claude-style grouped list (see 6) in sidebar for web; row `glyph name  age`; second dim line summary; PR chip; filter box; resume = click, Enter; keyboard j/k; pinned section. Opening a session does not mark it read until scrolled to the end. Title bar/tab shows `(2)` count.
15. Notifications: only three events (needs input, done/PR ready, failed); web Notification API only when tab unfocused; in-app: row moves to Needs input group + glyph turns amber + document.title prefix `(2) `; optional OSC-style bell sound off by default. No notification for ordinary progress.

Also copy: transcript/`/focus` quiet mode (final answer + one-line tool summaries), Jump-to-bottom pill with new-message count, sticky "last prompt" header, per-turn checkpoint `[rewind]`.

---------------------------------------------------------------------------
## 4. Spec: `<TermTranscript>` (Concierge + task conversations)
Purpose: render one ordered stream of typed events in a terminal-flavoured, keyboard-first, accessible list.
Event kinds: user, assistant_text (markdown, streaming), thinking, tool_call{kind: read|edit|shell|search|mcp|delegate, status: pending|running|ok|err|denied, title, meta, output?, diff?}, approval{id, scope, options, state}, plan{items}, agent_msg{from, to, body}, machine_event{machine, state, detail}, system/error, checkpoint, usage.
Layout: single column, max-width 100ch, JetBrains Mono / Berkeley Mono / ui-monospace 14px, line-height 1.5; 2ch gutter; no bubbles; blank line between turns; sticky composer; transcript role="log" aria-live="polite" (stream chunks throttled to ~250ms for screen readers; approvals aria-live="assertive").
Rows: each event is one `<article>` with glyph, verb, object, meta, right-aligned duration; collapsed by default if output > 10 lines or kind in {read, search, mcp}; shell/edit/approval/error default expanded while running then auto-collapse on success after 2s unless user expanded. Expand by click, Enter on focused row, or `o`; `O` expands all (Ctrl+O parity); expanded content never reflows rows above while user is scrolled up.
Status vocabulary (glyph + word, colour secondary): pending `○`, running animated `✻✽✢` , ok `●` (green), err `✗` (red), denied `⊘` (amber), waiting-for-you `▲` (amber), background `◌` (dim), done `∙`. Verbs present-continuous while running, past tense after: Reading→Read, Editing→Edited, Running→Ran, Delegating→Delegated.
Streaming: append-only DOM; cursor `▍` on the last streaming element; autoscroll follows only if within 80px of bottom; otherwise pill `↓ 3 new`. Markdown: code fences with language label top-right + copy; inline code with faint bg; tables allowed; no headings larger than 1.15em.
Approvals: inline, focusable, keys y/a/n/Esc/Tab (only while focus is in transcript or box, not while typing in composer); resolved state persists as a one-liner with who/when; multiple pending approvals stack and a `▲ 3 need you` banner pins above composer.
Composer: textarea, Enter send / Shift+Enter newline, IME-safe (ignore Enter while isComposing or keyCode 229 - ui-ux-pro-max tip); `/`, `@`, `!` triggers; Up arrow recalls history; Esc interrupts running turn (first press: "press Esc again to stop" hint, second stops); mode chip; steer/queue behaviour per pattern 12. Always keep a visible Send button for touch.
Footer: pattern 10, collapsible on narrow widths to `ctx 31% · $0.42`.
Theme: CSS variables; defaults dark `#0e1013` bg, `#d7dae0` fg, accent a single hue; light theme provided; follow prefers-color-scheme; ship 2-3 named themes (e.g. tokyonight-ish, gruvbox-ish, plain light); contrast >=4.5:1 for all text incl. dim (dim must not drop below 4.5:1 - common failure). Reduced motion: static glyphs.
Performance: virtualise past ~500 events; event ids stable; diffs lazy-highlighted.
Mobile: same layout, 16px side gutter, approval buttons >=44px tall alongside key hints (hints hidden on touch).

---------------------------------------------------------------------------
## 5. Agent-to-agent messages and machine state in the same language
Agent messages (Claude "Message from @sender", Amp agent-to-agent): dim row, diamond glyph, sender -> recipient, one-line preview, expandable:
```
◇ concierge → @mbp-01/runner   Run the migration tests on branch fix/login        ▸
◇ @mbp-01/runner → concierge   2 failures in auth.spec.ts; patch ready · PR #2048  ▸
```
Rules: dim fg (not part of user's conversation), body only on expand, never styled as assistant prose; delegation is a tool-kind `delegate`: `● Delegate  → mbp-01  "fix flaky login test"  ✽ running 2m` which doubles as a live link to that task's own transcript (same component, nested view, `⎿` connector). Returning result renders as `● Result  PR #2048  +42 -7  checks ✓`. Agent names get a stable /color tint like Claude agent view.
Machine state uses the same glyph set: `● online` (green) , `✽ working (2 tasks)`, `▲ needs you`, `◌ idle/asleep`, `✗ offline 12m` (red), `⊘ paused by policy`. Machine chip anywhere: `mbp-01 ●`. Machine events enter the transcript as dim system rows (`◌ mbp-01 came online · v0.4.2`) only when relevant to the active task; otherwise they live in a machines panel (list pattern 6 grouped Needs you > Working > Online > Offline, row: glyph, name, os, current task summary, last seen). Permission scope of approvals always names the machine so a user never approves "npm test" without knowing where it runs.
Provenance line under any approval/PR: `requested by concierge · on behalf of you · ran on mbp-01`.

---------------------------------------------------------------------------
## 6. Anti-patterns (seen or reported)
- Hiding the object of an action: "Read 3 files (ctrl+o)" without names [S, backlash].
- Random whimsical verbs that obscure state and make "done" ambiguous; spinner that lingers after completion [S].
- Chat bubbles, avatars, gradient cards, emoji status - breaks terminal register (also skill rule: SVG/glyph icons not emoji).
- Modal approval dialogs that cover the context needed to decide; approvals that don't show where/what scope "always" grants.
- Determinate progress bars for agent work with unknown length (ui-ux-pro-max "step X of N" advice misapplies).
- Colour-only status; dim text under 4.5:1.
- Toasts for errors/approvals; notifying on every tool call; notifying while the tab is focused.
- Auto-scroll hijacking while reading; layout jump when output expands above the viewport.
- Walls of inline diff for large edits; no diffstat.
- Rejecting one request silently rejecting others without telling user (opencode behaviour - if copied, say so in UI) [F].
- Fake terminal chrome (traffic-light dots, fake `$` prompts everywhere) - flavour, not cosplay.
- Enter-to-send that breaks CJK/IME composition.
- Unbounded queue vs steer ambiguity; no way to interrupt (Esc must always work).

---------------------------------------------------------------------------
## 7. Open gaps to verify before locking visuals
Screenshot-check: Claude Code desktop/web UI, Codex app, Cursor Agents Window status badges, Warp approval blocks, Amp thread view, Devin session list, Goose/Cline approval controls, Aider confirm/cost lines, Gemini footer. Official sources used are listed inline above; all fetched 2026-11-26.
