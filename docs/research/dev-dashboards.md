# Best-in-class dark developer dashboards: visual language to borrow

Date: 2026-11-26. Product: web app showing a developer's own machines, agent tasks, PRs, git history, logs, costs, plus agent chat.

## 0. How to read this

Confidence tags:
- [F] Fetched from the primary source this session: the vendor's own CSS/source repo, design-system page, docs or changelog. Hex values tagged [F] were read from the file, not guessed.
- [S] Secondary: third-party write-up, marketing-site CSS (not the app), or a value I converted/derived (OKLCH to hex, HSL to hex).
- [B] Background knowledge from memory of the product, not verified this session. Treat as a hypothesis to check in the live app.

Honesty notes:
- Most authenticated dashboards cannot be fetched. For closed products (Vercel app, Linear app, Railway app, Render, Fly, PlanetScale, Neon, Datadog, CircleCI, Buildkite, Warp) the dashboard internals are [B] or [S]. Marketing-site tokens are labelled as such.
- Best evidence came from open-source dashboards whose real tokens I read: Trigger.dev (agent/task runs, the closest analog to our app), Inngest, Temporal UI, Grafana, Supabase Studio, Cloudflare Kumo, GitHub Primer. Weight those most.
- Raw extracts (CSS dumps) are in `/private/tmp/claude-501/-Users-0x1-Documents-agentics/cd9addf4-1c1b-499f-a66f-29784de46533/scratchpad/research/raw/`.

---

## 1. Findings per product

### 1.1 Vercel + Geist
- Dark scale [F, read from vercel.com/geist CSS `.dark`]: background-100 `hsl(0 0% 4%)` = `#0a0a0a`; background-200 `#000`; gray-100 `#1a1a1a`, gray-200 `#1f1f1f`, gray-300 `#292929`, gray-400 `#2e2e2e`, gray-500 `#454545`, gray-600 `#888`, gray-700 `#8f8f8f`, gray-900 `#a1a1a1` (secondary text), gray-1000 `#ededed` (primary text).
- Step semantics [F]: 1 default bg, 2 hover bg, 3 active bg, 4 default border, 5 hover border, 6 active border, 7-8 high-contrast bg, 9 secondary text/icons, 10 primary text/icons. Same step meaning in every hue scale. This is the single most copyable token idea: one 10-step contract reused by gray/blue/red/amber/green/teal/purple/pink.
- Status hues dark [F]: blue-700 `#0071f6`, blue-900 `#50a8ff`; red-700 `#f13242`, red-900 `#ff5e63`; amber-700 `#ffb200`; green-700 `#00ab3e`, green-900 `#00ca52`; subtle tinted bgs at step 100-200 (e.g. red-100 `#330a11`, green-100 `#00250a`, blue-100 `#06193a`, amber-100 `#291800`).
- Rules [F]: use solid gray by default, gray-alpha only where background should show through; draw each border once (overlapping alpha borders show seams); shadows must be translucent.
- Typography [F]: classes `heading-72..14`, `label-20..12`, `copy-24..13`, `button-16/14/12`; mono variants `label-14-mono`, `label-13-mono`, `label-12-mono`, `copy-13-mono` (mono paired one size smaller than adjacent sans). Fonts Geist Sans/Mono.
- Status dot [F]: states QUEUED, BUILDING, READY, ERROR, CANCELED, DELETED; dot animates only in BUILDING/QUEUED, static at terminal states; optional sentence-case label; builds own aria-label; "color is not the only signal". Badge recommended for workflow runs, queue messages, cron jobs.
- Table [F]: parts Root/Colgroup/Header/Head/Body/Row/Cell/Footer; body flags striped/bordered/interactive/virtualize; guidance: empty state OUTSIDE the table, em dash for unknown, `tabular-nums` on numeric columns, Title Case headers.
- Navigation [F, changelog]: horizontal tabs replaced by a resizable, hideable sidebar; same links at team and project level; "projects as filter" scope switch; common developer workflows first; floating bottom bar on mobile. Became default for all users.
- Sources: https://vercel.com/geist/colors , https://vercel.com/geist/typography , https://vercel.com/geist/status-dot , https://vercel.com/geist/table , https://vercel.com/changelog/new-dashboard-navigation-available

### 1.2 Linear (2024 redesign, March 2026 refresh)
- Principles [F, Linear's own posts]: "Don't compete for attention you haven't earned" (task-central UI prominent, nav recedes); "Structure should be felt not seen" (dividers guide, never clutter).
- 2024: palette generated in LCH from 3 inputs (base, accent, contrast) instead of 98 variables; elevation (bg, panels, dialogs, modals) also generated; Inter Display for headings, Inter for text; reduced brand blue to be more neutral; denser, aligned sidebar/tabs/headers; display modes list/board/timeline/split/fullscreen; side panel for properties.
- 2026-03-12 refresh [F]: warmer, less saturated gray (old default was cool/blue-ish); sidebar "a few notches dimmer" so content wins; tabs compact, not full width, rounded; fewer icons, smaller, colored team-icon backgrounds removed; fewer separators with softer contrast; consistent headers/view controls; "Send comment on Enter" preference.
- Third-party token summary [S, of linear.app marketing, not the app]: bg `#08090a`, panel `#0f1011`, elevated `#191a1b`, `#28282c`; text `#f7f8f8` / `#d0d6e0` / `#8a8f98` / `#62666d`; accent indigo `#5e6ad2`, violet `#7170ff`; borders `#23252a`, `#34343a`, translucent white 5% and 8%; Inter Variable with `cv01, ss03`; Berkeley Mono; weights 300/400/510/590 (never 700); radii 2/4/6/8/12; elevation by stepping bg opacity 2/4/5% plus hairline, not shadows.
- Linear real kbd chip [F, from site CSS]: `--kbd-bg` dark `#3b3d45`, 15% white on dark panels.
- Sidebar width, row height, palette internals: not found; [B] sidebar ~244px, issue row ~44px with 13px text, palette Cmd+K.
- Sources: https://linear.app/now/behind-the-latest-design-refresh , https://linear.app/changelog/2026-03-12-ui-refresh , https://linear.app/now/how-we-redesigned-the-linear-ui , https://cdn.jsdelivr.net/npm/oh-my-opencode@4.18.2/dist/skills/frontend/references/design/linear.app.md

### 1.3 Railway
- Product model [F, docs/changelog]: dashboard of projects; per-project "canvas" (service cards you place in groups/"buckets"); failing card names the failure inline ("Build failed.") so you need not open logs; cron cards show last-run result; alerts pop in the canvas and link to observability; logs filter by service/replica/deployment; March 2026 project UI refresh and an AI agent panel aware of services/deployments/logs.
- Marketing-site dark tokens [F CSS, S for app]: background `hsl(250 24% 9%)` = `#13111c`; secondaryBg `hsl(250 21% 11%)` = `#181622`; gray-50 `#1c1a28`, gray-100 `#211f2d`, gray-200 `#33323e`, gray-300 `#545260`, gray-500 `#878593`, gray-900 `#f2f1f3`; agents accent `#A78BFE`; status scales built as dark tinted fills (green-100 `hsl(152 26% 11%)`) plus mid fg (green-600 `hsl(152 38% 60%)`). Purple-tinted neutrals are Railway's signature.
- Takeaway: failure reason printed on the card; tinted-fill + lighter-fg status chip; one signature hue in neutrals.
- Sources: https://railway.com/changelog/2025-12-05-smart-canvas.md , https://docs.railway.com/overview/the-basics

### 1.4 Render, Fly.io, PlanetScale, Neon
- Dashboards are auth-walled; only marketing CSS read.
- Render [S]: dark table border `#4d4d4d`, hover `#272727`; greens `#00db7c`, `#009e7a`. App look [B]: dark gray, left sidebar of service types, service page with Events/Logs/Metrics tabs, deploy rows with commit hash and green/red dot.
- Fly.io [S]: indigo-tinted gray scale `#121226`, `#202237`, `#373953`, `#676b89`, `#9698b6`; Fragment Mono. Dashboard [B]: Machines table with state, region, size, image, "started/stopped" colors; Fly Metrics via Grafana.
- PlanetScale [S]: neutral `#111`, `#1a1a1a`, `#2b2b2b`, `#414141`, `#a1a1a1`; mono-first marketing. App [B]: query insights with sparkline columns and p50/p99 numbers in mono, branches as git-like list.
- Neon [S]: Inter, near-black `#18191b`, `#131415`. Console [B]: project to branches tree, compute status chip (Active/Idle), usage meters with thin bars, SQL editor.

### 1.5 Supabase Studio
- Open-source tokens [F, packages/ui/build/css/themes/dark.css]: OKLCH-style generation: hue 157.5, chroma 0.005 (almost neutral, faint green), `--surface: 0.19` lightness, `--elevation-step: 0.025`, `--contrast: 0.5`, `--field-alpha: 0.12`. My conversion [S]: surface `#121413`, +1 step `#181a18`, +2 `#1d201e`. Brand `hsl(153 60% 53%)` ~ `#3ecf8e`; warning `hsl(39 100% 43%)`; destructive `hsl(10 78% 54%)`.
- Design-system rules [F]: studio uses `bg-surface-100/200/300` (not the darker marketing bg); primary text is bright in dark, deeper "solid" plate for button fill so buttons don't read lime; `ring` focus uses brighter primary; inline code 12px beside 13px text, never below 12px; use accent text colors sparingly.
- Studio layout [B]: narrow icon rail (~48px) + contextual secondary sidebar (~220px) + content; table editor is a dense spreadsheet.
- Sources: https://raw.githubusercontent.com/supabase/supabase/master/packages/ui/build/css/themes/dark.css , https://github.com/supabase/supabase/blob/master/apps/design-system/content/docs/color-usage.mdx

### 1.6 Sentry
- Marketing dark [F CSS]: `--bg-primary #1f1633`, `--bg-secondary #181225`, code bg `#150f23`; heavily purple-tinted. App dark [B] is similar purple-gray.
- Patterns [B]: issue list rows with title (mono for function), culprit line, sparkline (14d) and events/users counts at right; stack trace as collapsible frames, "in app" frames emphasized, grey for library frames; breadcrumbs timeline; level badge (fatal/error/warning/info) as left colored text.

### 1.7 Grafana (open source theme)
- Dark tokens [F, grafana-data/src/themes]: canvas `#111217`, page/primary `#181b1f`, secondary/elevated `#22252b`, secondary button `#2c2f35`; text primary `rgb(204 204 220)` = `#ccccdc`, secondary 65% alpha of same; borders alpha of the same base: weak 12%, medium 20%, strong 30%; link/primary `#6e9fff` (button `#3d71d9`); success text `#6ccf8e` (fill `#1a7f4b`); warning/orange `#fbad37` / `#ff9900`; error `#ff5286` / `#d10e5c`; hover action alpha 8-16%; base font 14px.
- Takeaway: borders as translucent tint of the text color rather than separate grays: tidy, themeable. Panels = `#181b1f` on `#111217` canvas with 1px weak border, 2px radius [B].

### 1.8 Datadog
- DRUIDS design system [F, blog]; dark mode since 2019 with light text on darker widgets, toggle Ctrl+Opt+D [F]. Log Explorer side panel: top section context (attributes, trace ID link), lower section content/JSON, facets creatable from attributes, copy JSON [F docs].
- Dense [B]: ~28px rows, mono log lines, facet sidebar left with counts, time-range picker top-right, correlated trace/log/metric linking.
- Sources: https://www.datadoghq.com/blog/introducing-datadog-darkmode.md , https://docs.datadoghq.com/logs/explorer/side_panel/

### 1.9 PostHog
- Fetched marketing only (tokens not useful). [B]: dense left sidebar with pinned items, tabs-in-tabs, insight cards with line charts, session-replay list as rows with duration and activity-score bar, `Cmd+K` command bar with search; playful but not our tone.

### 1.10 Raycast
- Site dark tokens [F CSS]: bg ladder `#101111`, `#18191a`, `#313133`, `#494b4d`; fg `#f4f4f6`, `#c2c7ca`, `#78787c`, `#5e6366`; border `#242728`; status `#59d499` green, `#ffc533` yellow, `#ff6161` red, each with 15% alpha tint (`#59d49926`) for chips; window bg `#111217`; Inter.
- Command palette pattern [B]: one 750x~480 window, 44-ish px search input, grouped sections with small uppercase-ish captions, row = icon 20px + title + dim subtitle + right-aligned type/shortcut, selected row = subtle 8% white fill, footer bar with action + `Cmd+K` actions menu and `esc`.
- Source: https://www.raycast.com (CSS)

### 1.11 Resend
- Site CSS [F]: radix-style 12-step alpha scales (`--green-a1..a12`, `--red-a1..a12`); mono pervasive (`var(--font-mono)`); serif display (Domaine) on marketing only. [B] dashboard: near-black, very thin borders, emails table with status chips (Delivered/Bounced/Opened), event timeline inside email page, minimal chrome.

### 1.12 Cloudflare (Kumo)
- Open source [F, cloudflare/kumo theme-kumo.css], dark via `light-dark()`: canvas `oklch(10%)` ~ `#030303`, elevated 12% ~ `#060606`, recessed 15% ~ `#0b0b0b`, base (cards) 17% ~ `#0f0f0f`, fill/tint 26.9% ~ `#262626`, interact 37.1% ~ `#404040`, line 32% ~ `#333333` (hex are my conversions [S]); text default `#f5f5f5`, subtle `#a1a1a1`, inactive 43.9% ~ `#525252`; brand orange `#f6821f`; success emerald-400 `oklch(76.5% .177 163)`; danger red-600; info blue-500; warning `oklch(64.5% .168 50)`; status "tint" = same hue at 17-37% alpha as background of banners/badges.
- Note: surfaces here run darker than page (recessed lighter than canvas): near-OLED black with very small steps. Legit but harder to separate layers than Trigger/Geist.

### 1.13 GitHub (Primer dark, Actions, PR)
- Tokens [F, @primer/primitives 9.0.3 dark.css]: bg default `#0d1117`, muted `#151b23`, inset `#010409`, emphasis `#3d444d`; border default `#3d444d`, muted `#3d444db3`, emphasis `#656c76`; fg default `#f0f6fc`, muted `#9198a1`; accent `#4493f8` (emphasis bg `#1f6feb`, muted bg `#388bfd1a`); success `#3fb950` (emphasis `#238636`, muted `#2ea04326`); danger `#f85149` (`#da3633`, `#f851491a`); attention `#d29922` (`#9e6a03`, `#bb800926`); done/merged `#ab7df8` (`#8957e5`, `#ab7df826`); neutral-muted `#656c7633`; control rest `#212830`, hover `#262c36`.
- Diff colors [F]: addition line bg `#2ea04326`, word `#2ea04366`; deletion line `#f8514926`, word `#f8514966`; diff text `#f0f6fc`. Pattern: line = 15% alpha tint, changed words = 40% alpha of same hue.
- Type [F]: body-small 12px, body-medium 14px, body-large 16px, title-small 16, medium 20, large 32; monospace stack `ui-monospace, SFMono-Regular, SF Mono, Menlo, Consolas`.
- Display palette dark [F] gives muted-bg/emphasis/border triples for blue/green/orange/purple/red/yellow/gray. Gray display muted `#1c1c1c`, border `#2a2b2d`.
- Actions run page [F docs, S layout]: left sidebar lists jobs, step accordion with "Set up job"/"Complete job", log search box top right filtering expanded steps only, per-step timestamps and duration, ANSI color. Status icons [B]: queued = yellow dot, in progress = yellow spinning ring, success = green check circle, failure = red x circle, cancelled/skipped = gray slash circle.
- PR page [B]: header title + `#123`, state pill (Open green / Merged purple / Closed red / Draft gray), tabs Conversation/Commits/Checks/Files changed with count chips, merge box with checks list.
- Sources: https://unpkg.com/@primer/primitives@9.0.3/dist/css/functional/themes/dark.css , https://primer.style/product/primitives/color/ , https://docs.github.com/en/actions/how-tos/monitor-workflows/use-workflow-run-logs

### 1.15 Buildkite and CircleCI
- Buildkite [F docs, partial]: build page lists jobs; primary action is state-aware (Retry failures / Rebuild / New build) with a dropdown for the rest; job footer shows exit status and signal reason; build-history shown as mini colored bars with hover tooltips. Brand green `#00ff93` ... `#002f17` [F marketing]. [B] log viewer: ANSI, collapsible groups from `~~~`/`---` markers, timestamps toggle, jump-to-end follow.
- CircleCI [S]: marketing CSS only. [B] workflow graph (DAG of jobs as boxes with left status border), job step list with durations, "rerun from failed".
- Pattern to take: state-aware primary button; build-history bar strip.

### 1.16 Temporal UI (open source)
- Docs [F]: workflow list table with filters on status/ID/type/time; Saved Views (max 20, shareable as URL; relative times saved absolute except NOW()); built-in "Task Failures" view; detail page has Timeline, All, Compact, JSON views of event history; relationships tree, workers, pending activities, call stack; actions request cancellation/signal/reset/terminate plus "Start Workflow Like This One"; times switchable UTC/Local/Relative.
- Theme [F, src/lib/theme/io]: semantic structure background/content/surface/border/interactive; surfaces use neutral-9..12 scale, borders are alpha slate (30/50/70%), status surfaces are 12-step 12 scale tinted (`blue[12]`, `green[12]`, `amber[12]`, `red[12]`), status content at step 7. Default theme is light.
- Takeaway: Compact vs Timeline vs JSON toggle on the same record; saved views in URL; Time format toggle.

### 1.17 Inngest (open source)
- Tokens [F, tokens.css `.dark`]: carbon 1000 `rgb(8 8 8)` canvas/surface base; 950 `#121212` subtle/code editor/overlay; 900 `#242424` muted, modal, table header; 800 `#353535` subtle border; 700 `#4b4b4b` muted border, surface-muted; 400 `#9b9b9b` muted text; 200 `#cccccc` subtle text; 50 `#f6f6f6` base text. Success `matcha`: text 300 `#9adab3`, primary button 600 `#027a48`, border 500 `#2c9b63`; error `ruby`: text 300 `#fdbcb8`, 500 `#f54a3f`; warning `honey`: 300 `#fcc43f`, 500 `#d56b13`; info/active border `breeze` 500 `#2389f1`, link 400 `#52b2fd`. Fonts CircularXX / CircularXXMono (mono for ids and data).
- Run page [F docs]: Summary (status, error), trigger details, event payload, input/output, Timeline of steps with timing; expand failed step to see every retry's error/time; Runs filters by status, time, app; search by CEL expression.
- Pattern: status colors in three tiers (bg tint / border / fg text) per semantic.

### 1.18 Trigger.dev (open source, closest analog)
- Raw palette [F, tailwind.css]: charcoal 1000 `#0b0c0f`, 950 `#0d0e12`, 900 `#121317`, 850 `#15171a`, 800 `#1a1b1f`, 775 `#1c1e21`, 750 `#212327`, 700 `#272a2e`, 650 `#2c3034`, 600 `#3b3e45`, 550 `#4d525b`, 500 `#5f6570`, 400 `#878c99`, 300 `#b5b8c0`, 200 `#d7d9dd`, 100 `#e8e9ec`.
- Semantic dark [F]: bg deep `#121317` (page), dimmed `#15171a`, bright `#1a1b1f`, hover `#212327`, raised `#272a2e` (700), selected `#2c3034`, control `#3b3e45`, input bg `#212327`; grid/dividers `#212327` (dimmed) and `#272a2e` (bright); borders bright `#3b3e45`, brighter `#4d525b`, brightest `#5f6570`; text bright `#d7d9dd`, dimmed `#878c99`, faint `#5f6570`; link lavender-400 `#826dff`, hover `#bab2ff`, accent fill lavender-600 `#6532f5` (chosen so white text has 4.5:1).
- Status [F]: success mint-500 `#28bf5c`; pending/running blue-500; warning amber-500; error rose-600; log trace purple-500; cancelled/expired/waiting = text-faint. Environment colors: dev pink, staging orange, prod mint, preview blue. blue/amber/rose-500 are Tailwind defaults [B]: `#3b82f6`, `#f59e0b`, `#e11d48`.
- Fonts [F]: Geist Variable + Geist Mono Variable. Text sizes: `xxs` 0.65rem/12px lh, `2sm` 0.8125rem(13px)/14px lh, tables `text-xs` (12px) with `px-3 py-3` cells and `px-3 py-2.5 pb-3 text-sm` headers; log rows `font-mono text-xs` with truncating message; badges `h-5.5` (22px).
- Status icons [F, TaskRunStatus.tsx]: distinct SHAPE per status, not just color: executing = spinner (blue), pending/queued/dequeued = stack icon (faint / blue), delayed = clock (faint), waiting-to-resume = hourglass (faint), retrying = circular arrows (blue), paused = pause-circle (amber-300), canceled = no-symbol (faint), completed = check-circle (green), failed = x-circle (red), system failure = bug, crashed = fire (red), timed out = custom clock-x, expired = trash (faint), interrupted = bolt-slash (red). 13 run statuses documented [F docs].
- Themes: dark, black, light, white, plus a `--theme-contrast` slider using `color-mix` between adjacent charcoal steps [F]. Great pattern: one contrast dial.
- Other [F]: runs table with agent session statuses (ACTIVE/CLOSED/EXPIRED); usage table; run cost fields `costInCents`, `durationMs` surfaced in API.
- Sources: https://github.com/triggerdotdev/trigger.dev/blob/main/apps/webapp/app/tailwind.css , .../components/runs/v3/TaskRunStatus.tsx , https://trigger.dev/docs/runs

### 1.19 Warp
- Docs [F via search]: agent conversations list in a left panel; Agent Management panel tracks multiple parallel local+cloud agents; terminal mode vs agent mode in one universal input; terminal blocks (command+output as a unit) attachable as context to an agent; conversations menu shortcut.
- Marketing CSS [F]: black surfaces, accent `#edf872` (acid yellow) dark / `#2a1eff` light, Inter plus Azeret Mono. Blocks pattern [B]: each command+output is a card-like block with timestamp/duration/exit status in the header, hover actions (copy, share, bookmark), sticky block header when scrolling long output.
- Takeaway for us: agent run = block; collapse long output; actions on hover; list of parallel agents with status in a left panel.

### 1.20 Gaps
No reliable fetch of dashboards for Render, Fly, PlanetScale, Neon, CircleCI, Buildkite log viewer, PostHog app, Datadog app: layout specifics there are [B]. Nothing here should be copied pixel-for-pixel without checking the live product.

---

## 2. Token comparison (dark)

All hex [F] unless marked. "Row" = list/table row height; [B] unless a source says otherwise.

| Product | App bg | Panel/raised | Hover/selected | Border | Text 1 / 2 / 3 | Accent | Success / run / warn / error | Radius | Row | Base font |
|---|---|---|---|---|---|---|---|---|---|---|
| Geist (Vercel) | `#0a0a0a` (bg200 `#000`) | `#1a1a1a` | `#1f1f1f` / `#292929` | `#2e2e2e` (hover `#454545`) | `#ededed` / `#a1a1a1` / `#8f8f8f` | blue `#0071f6` | `#00ab3e` / `#0071f6` / `#ffb200` / `#f13242` | 6 [B] | 40-48 [B] | 14 (label-14), mono 13 |
| GitHub Primer | `#0d1117` | `#151b23` (inset `#010409`) | ctl `#212830` / `#262c36` | `#3d444d` | `#f0f6fc` / `#9198a1` / n/a | `#4493f8` | `#3fb950` / `#4493f8` / `#d29922` / `#f85149`; merged `#ab7df8` | 6 [B] | 40 [B] | 14 body, 12 small |
| Trigger.dev | `#121317` | `#1a1b1f`, raised `#272a2e` | `#212327` / `#2c3034` | `#3b3e45` (grid `#212327`) | `#d7d9dd` / `#878c99` / `#5f6570` | lavender `#826dff` | `#28bf5c` / blue-500 / amber-500 / rose-600 | 4-8 [B] | ~40 (py-3, 12px) | 12 table, 13 `2sm`, mono 12 |
| Inngest | `#080808` | `#121212` / `#242424` | `#353535` [S] | `#353535` / `#4b4b4b` | `#f6f6f6` / `#cccccc` / `#9b9b9b` | green `#2c9b63`; active border blue `#2389f1` | `#9adab3` text / `#52b2fd` / `#fcc43f` / `#fdbcb8` | 6 [B] | n/a | 14, mono CircularXXMono |
| Grafana | `#111217` | `#181b1f` / `#22252b` | alpha 8-16% of `#ccccdc` | `#ccccdc` @12/20/30% | `#ccccdc` / @65% / n/a | `#6e9fff` | `#6ccf8e` / `#6e9fff` / `#fbad37` / `#ff5286` | 2 [B] | 30-36 [B] | 14 |
| Supabase Studio | ~`#121413` [S] (L .19, +.025/step) | `#181a18` / `#1d201e` [S] | n/a | alpha field .12 | L .95 / .8 / .65 of fg | brand `#3ecf8e` | brand / n/a / `hsl(39 100% 43%)` / `hsl(10 78% 54%)` | 6 [B] | 32-36 [B] | 13-14, code 12 |
| Cloudflare Kumo | ~`#030303` canvas, `#0f0f0f` base [S] | `#0b0b0b` recessed | fill `#262626` / `#404040` [S] | `#333333` [S] | `#f5f5f5` / `#a1a1a1` / `#525252` | orange `#f6821f` | emerald-400 / blue-500 / `oklch(64.5% .168 50)` / red-600 | 8 [B] | n/a | 14 |
| Railway (site) | `#13111c` | `#181622`, `#1c1a28` | `#211f2d` | `#33323e` | `#ffffff` / `#878593` / `#545260` | `#A78BFE` | green fg `hsl(152 38% 60%)` ... | 8 [B] | n/a | 14 |
| Raycast (site) | `#101111` | `#18191a` | `#313133` | `#242728` | `#f4f4f6` / `#c2c7ca` / `#78787c` | red `#ff6363` | `#59d499` / n/a / `#ffc533` / `#ff6161` | 8-12 | 36-44 [B] | 13-14 |
| Linear [S] | `#08090a` | `#0f1011`, `#191a1b` | `#28282c` | `#23252a`, rgba(255,255,255,.05/.08) | `#f7f8f8` / `#d0d6e0` / `#8a8f98` | `#5e6ad2` / `#7170ff` | `#27a644` / n/a | 6 / 8 | ~44 [B] | 13-15; mono Berkeley |
| Sentry (site) | `#1f1633` | `#181225` | n/a | n/a | `#fff` / n/a | purple | n/a | n/a | n/a | n/a |
| Warp (site) | `#000` | `#000` | n/a | n/a | n/a | `#edf872` | n/a | n/a | n/a | n/a |

Quick reads:
- Layer gap is small in the best ones: 2-4 L-points per step (Geist 4/10/12%, Trigger `#121317 -> #1a1b1f -> #272a2e`). Anything below ~2 points is invisible on cheap monitors; anything above ~8 per step feels heavy.
- Borders: either solid 1-2 steps above the surface (Geist `#2e2e2e`, Trigger `#3b3e45`) or alpha of text color (Grafana 12/20/30%, Linear 5/8%).
- Text secondary sits at ~63-70% luminance (`#a1a1a1`, `#9198a1`, `#878c99`). Tertiary (`#5f6570`, `#545260`) fails 4.5:1 and is only OK for non-essential decoration. Don't put data in it.
- Status fg hues cluster: green `#3fb950`..`#00ca52`, blue `#4493f8`..`#52b2fd`, amber `#d29922`..`#ffb200`, red `#f85149`..`#ff5e63`. Tinted bg is the same hue at 10-26% alpha, or a dark step-100 (`#330a11`).

Type scales in practice:
- Table/data text 12-13px mono or sans, label/control 13-14px, section heading 14-16px/600, page title 20px, no giant headings inside app chrome. Trigger: 12 / 13 / 14. Supabase code 12 beside 13. Primer 12/14/16. Geist labels 12/13/14, copy 13/14.
- Mono for: ids, hashes, paths, timestamps, durations, costs, log lines, counters. Geist's rule: mono one size smaller than adjacent sans.

---

## 3. Layout skeletons

| Product | Skeleton |
|---|---|
| Vercel [F+B] | Top bar (scope switcher team>project, search, notifications) + resizable, hideable left sidebar; content ~1200-1400px centered with generous top padding; sub-nav in sidebar, not horizontal tabs (changed). |
| Linear [B] | Left sidebar ~244px (dimmed since 2026) + main list + optional right properties panel; header with breadcrumb, view options and filter chips; no max width, rows full bleed. |
| Railway [F+B] | Top bar with project/environment pickers; full canvas of service cards; right-side drawer on card click with tabs Deployments/Variables/Metrics/Settings; logs in the drawer bottom. |
| Supabase [B] | 48px icon rail + 200-240px contextual sidebar + content; full-bleed tables. |
| GitHub [B] | Header 64px (+ repo tabs row), content max ~1280px; Actions run: left job list ~290px, right log panel. |
| Grafana [B] | Left nav collapsible, top: breadcrumb + time-range picker + refresh; grid of panels on 24-col. |
| Datadog [B] | Left nav, facet sidebar (log explorer), list, right side-panel on row click. |
| Temporal [F] | Left nav with namespace switcher, workflow table with filters, detail with tabs. |

Consensus: left sidebar 220-250px collapsible, thin top bar (36-48px) with breadcrumbs + search + global actions, content full-width for tables/logs but max ~1200-1280px for forms/settings, details open in a right side panel (resizable) rather than navigating away.

---

## 4. The 15 patterns worth copying (with recipes)

Common tokens used in recipes (define on `:root`, see spec in section 7):
`--bg-0 --bg-1 --bg-2 --bg-3 --bd-0 --bd-1 --bd-2 --tx-1 --tx-2 --tx-3 --accent --ok --run --warn --err --done --idle --mono --sans --r-sm --r-md`.

### P1. Task row (agent task / run row)  from Trigger.dev + Linear
Anatomy: status icon (shape + color) | title (13px sans) + dim mono id | branch/PR chip | machine | duration (mono, tabular) | cost (mono) | relative time | hover actions. 36-40px high, 1px bottom border, selected = left 2px accent bar + bg-3, no zebra.
```html
<div class="row" role="row" tabindex="0" aria-selected="false">
  <span class="st st-run" aria-label="Running"><i class="spin"></i></span>
  <span class="t"><b>fix flaky auth test</b><code>run_8f2a</code></span>
  <span class="chip">feat/auth-retry</span>
  <span class="dim">mbp-0x1</span>
  <span class="num">02:14</span><span class="num">$0.42</span>
  <time class="dim" datetime="...">12s ago</time>
</div>
```
```css
.row{display:grid;grid-template-columns:20px minmax(0,1fr) 160px 110px 64px 64px 72px;
  align-items:center;gap:12px;height:38px;padding:0 12px;border-bottom:1px solid var(--bd-0);font:13px/1 var(--sans);color:var(--tx-1);position:relative}
.row:hover{background:var(--bg-2)}
.row[aria-selected=true]{background:var(--bg-3)}
.row[aria-selected=true]::before{content:"";position:absolute;left:0;top:6px;bottom:6px;width:2px;background:var(--accent);border-radius:2px}
.row:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}
.t{display:flex;gap:8px;align-items:baseline;min-width:0}.t b{font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.t code,.num{font:12px var(--mono);color:var(--tx-2);font-variant-numeric:tabular-nums}.num{text-align:right}
.dim{color:var(--tx-2);font-size:12px}
```

### P2. Machine card  from Railway canvas + Fly machines
Card shows name, state dot, OS/arch, last heartbeat, CPU/mem sparkline, running tasks. Failure/reason printed on card, not hidden in a tooltip.
```html
<article class="mc">
  <header><span class="dot ok"></span><b>mbp-0x1</b><span class="dim">darwin-arm64</span><kbd>g m</kbd></header>
  <div class="kv"><span>cpu</span><b class="num">34%</b><svg class="spark" viewBox="0 0 80 18"><polyline points="0,14 10,12 20,13 30,8 40,9 50,5 60,7 70,4 80,6"/></svg></div>
  <div class="kv"><span>tasks</span><b class="num">3 running</b></div>
  <footer class="dim">heartbeat 2s ago</footer>
</article>
```
```css
.mc{background:var(--bg-1);border:1px solid var(--bd-1);border-radius:var(--r-md);padding:12px;display:grid;gap:8px;width:260px}
.mc:hover{border-color:var(--bd-2)}
.mc header{display:flex;gap:8px;align-items:center;font-size:13px}.mc header kbd{margin-left:auto}
.kv{display:grid;grid-template-columns:48px auto 1fr;gap:8px;align-items:center;font:12px var(--mono);color:var(--tx-2)}
.spark{width:80px;height:18px;justify-self:end}.spark polyline{fill:none;stroke:var(--run);stroke-width:1.5;vector-effect:non-scaling-stroke}
.dot{width:8px;height:8px;border-radius:50%;background:var(--idle)}.dot.ok{background:var(--ok);box-shadow:0 0 0 3px color-mix(in srgb,var(--ok) 20%,transparent)}
```
Offline machine: gray hollow dot, whole card text-2, "last seen 3h ago" in place of heartbeat (never red unless it was expected online).

### P3. Live log panel  from GitHub Actions + Trigger logs + Buildkite
Mono 12px/18px, gutter with line numbers, timestamp column toggle, ANSI colors mapped to tokens, sticky "Follow" pill, filter/search at top, level as left colored letter, virtualized.
```html
<section class="log" aria-label="Run logs">
  <header class="logbar"><input placeholder="Filter  /" aria-label="Filter logs"><label><input type="checkbox"> timestamps</label><button class="follow" aria-pressed="true">Following <kbd>f</kbd></button></header>
  <div class="lines" role="log" aria-live="off">
    <div class="ln"><i>128</i><time>14:02:11.482</time><span class="lv i">I</span><span>checked out main @ a1b2c3d</span></div>
    <div class="ln e"><i>129</i><time>14:02:12.031</time><span class="lv">E</span><span>TypeError: x is undefined</span></div>
  </div>
</section>
```
```css
.log{background:var(--bg-0);border:1px solid var(--bd-1);border-radius:var(--r-md);display:flex;flex-direction:column;min-height:0}
.logbar{display:flex;gap:12px;align-items:center;padding:6px 8px;border-bottom:1px solid var(--bd-0);font-size:12px}
.lines{overflow:auto;font:12px/18px var(--mono);padding:4px 0}
.ln{display:grid;grid-template-columns:44px 96px 14px 1fr;gap:8px;padding:0 12px;white-space:pre-wrap;word-break:break-word}
.ln:hover{background:var(--bg-2)} .ln i{color:var(--tx-3);text-align:right;user-select:none;font-style:normal}
.ln time{color:var(--tx-3)} .lv{color:var(--tx-3)} .ln.e{background:color-mix(in srgb,var(--err) 8%,transparent)} .ln.e .lv{color:var(--err)}
.follow[aria-pressed=true]{color:var(--ok)}
```
Behaviors: auto-follow stops when user scrolls up (show "jump to latest, N new"); search highlights; `aria-live="off"` on the stream, a separate polite status line announces "run failed". Copy line permalink on gutter click.

### P4. Diff view  from GitHub Primer
Line bg = hue at 15% alpha, changed words at 40%; gutter two columns; hunk header muted; sticky file header.
```html
<div class="file"><header><b>src/auth.ts</b><span class="num"><i class="a">+12</i> <i class="d">-3</i></span></header>
<div class="hunk">@@ -40,6 +40,9 @@ export function login()</div>
<div class="dl del"><i>41</i><i></i><code>-  return token</code></div>
<div class="dl add"><i></i><i>41</i><code>+  return refresh(token)</code></div></div>
```
```css
.file{border:1px solid var(--bd-1);border-radius:var(--r-md);overflow:hidden;background:var(--bg-0)}
.file>header{position:sticky;top:0;display:flex;justify-content:space-between;padding:8px 12px;background:var(--bg-1);border-bottom:1px solid var(--bd-1);font:12px var(--mono)}
.hunk{background:color-mix(in srgb,var(--run) 10%,transparent);color:var(--tx-2);font:12px/20px var(--mono);padding:0 12px}
.dl{display:grid;grid-template-columns:48px 48px 1fr;font:12px/20px var(--mono)}.dl i{color:var(--tx-3);text-align:right;padding-right:8px;font-style:normal;user-select:none}
.dl code{padding-left:8px;white-space:pre}
.add{background:rgba(46,160,67,.15)}.add code{box-shadow:inset 2px 0 var(--ok)}
.del{background:rgba(248,81,73,.15)}.del code{box-shadow:inset 2px 0 var(--err)}
.add mark{background:rgba(46,160,67,.40);color:inherit}.del mark{background:rgba(248,81,73,.40);color:inherit}
```
Do: keep the `+`/`-` glyph and the 2px edge so diff is not hue-only. Collapse unchanged context with "Expand 40 lines".

### P5. Timeline (git history / run steps)  from Temporal + Inngest + GitHub
Vertical rail with nodes, monospace sha, relative time; for runs, a waterfall bar per step.
```html
<ol class="tl">
  <li class="done"><i></i><div><b>Merge #214 "retry auth"</b><code>a1b2c3d</code><time>3h</time></div></li>
  <li class="fail"><i></i><div><b>step: test</b><code>exit 1</code><span class="bar"><s style="--s:12%;--w:48%"></s></span></div></li>
</ol>
```
```css
.tl{list-style:none;margin:0;padding:0 0 0 14px;border-left:1px solid var(--bd-1)}
.tl li{position:relative;padding:6px 0 6px 14px;font-size:13px}
.tl i{position:absolute;left:-19px;top:11px;width:9px;height:9px;border-radius:50%;background:var(--bg-0);border:2px solid var(--idle)}
.tl .done i{border-color:var(--done)}.tl .fail i{border-color:var(--err)}
.tl code,.tl time{font:12px var(--mono);color:var(--tx-2);margin-left:8px}
.bar{display:block;height:6px;background:var(--bg-2);border-radius:3px;position:relative;margin-top:6px}
.bar s{position:absolute;left:var(--s);width:var(--w);top:0;bottom:0;border-radius:3px;background:var(--err)}
```
Provide a Timeline / Compact / JSON switcher like Temporal. In failure, expand to show all retries (Inngest).

### P6. Usage sparkline and cost bars  from Neon/PlanetScale/Vercel usage
Tiny inline SVG, no axes, last value emphasized, area at 12% alpha, tooltip on hover, fixed y-scale per column so rows compare. Keep numbers in mono next to it.
```html
<div class="usage"><span class="num">$18.40</span><svg viewBox="0 0 120 24" class="sp"><path class="area" d="M0 20 L20 16 L40 18 L60 9 L80 11 L100 5 L120 7 V24 H0Z"/><path class="ln" d="M0 20 L20 16 L40 18 L60 9 L80 11 L100 5 L120 7"/><circle cx="120" cy="7" r="2"/></svg><span class="dim">7d</span></div>
```
```css
.sp{width:120px;height:24px}.sp .ln{fill:none;stroke:var(--accent);stroke-width:1.5;vector-effect:non-scaling-stroke}
.sp .area{fill:color-mix(in srgb,var(--accent) 12%,transparent)}.sp circle{fill:var(--accent)}
.meter{height:4px;background:var(--bg-3);border-radius:2px}.meter>i{display:block;height:100%;background:var(--accent);border-radius:2px}
.meter.warn>i{background:var(--warn)}.meter.err>i{background:var(--err)}
```
Do: also provide a data table fallback and exact numbers; budget line as dashed horizontal; pulse only the last point, and only under `prefers-reduced-motion: no-preference`.

### P7. Status pills / icons  from Geist status dot + Trigger shapes + Primer
Shape + color + label. Terminal states are static, active states animate.
```html
<span class="pill ok"><svg class="ic">check-circle</svg>Completed</span>
<span class="pill run"><i class="spin"></i>Running</span>
<span class="pill err"><svg class="ic">x-circle</svg>Failed</span>
<span class="pill idle"><svg class="ic">clock</svg>Queued</span>
```
```css
.pill{display:inline-flex;align-items:center;gap:6px;height:22px;padding:0 8px;border-radius:11px;font:500 12px/1 var(--sans);
  color:var(--c);background:color-mix(in srgb,var(--c) 14%,transparent);box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--c) 28%,transparent)}
.ok{--c:var(--ok)}.run{--c:var(--run)}.warn{--c:var(--warn)}.err{--c:var(--err)}.done{--c:var(--done)}.idle{--c:var(--idle)}
.spin{width:12px;height:12px;border:2px solid color-mix(in srgb,var(--run) 30%,transparent);border-top-color:var(--run);border-radius:50%;animation:s .8s linear infinite}
@keyframes s{to{rotate:360deg}}@media(prefers-reduced-motion:reduce){.spin{animation-duration:2.4s}}
```
Shape map: running spinner, queued clock/stack, waiting hourglass, retrying arrows, paused pause-circle, success check-circle, failed x-circle, canceled slash-circle, crashed flame, timed-out clock-x, merged git-merge (purple), open PR git-pull-request (green), draft dashed circle (gray).
In dense lists use the bare icon (no pill); pills only in headers/detail.

### P8. Sidebar  from Linear 2026 + Vercel + Supabase
Width 232px (resizable 200-320, collapses to 48px rail). Sections: workspace switcher, search/`Cmd+K`, primary nav (Machines, Tasks, PRs, History, Logs, Costs), pinned/recent machines with live dots, footer user + status. Dimmed relative to content (Linear: "a few notches dimmer": nav text tx-2, active tx-1).
```html
<nav class="sb" aria-label="Primary">
  <button class="ws">agentics <kbd>⌘K</kbd></button>
  <a class="ni" aria-current="page"><svg/>Tasks<span class="ct">12</span></a>
  <a class="ni"><svg/>Machines<span class="ct">3</span></a>
  <h6>Machines</h6><a class="ni"><i class="dot ok"></i>mbp-0x1</a>
</nav>
```
```css
.sb{width:232px;background:var(--bg-0);border-right:1px solid var(--bd-0);padding:8px;display:flex;flex-direction:column;gap:2px}
.ni{display:flex;align-items:center;gap:8px;height:28px;padding:0 8px;border-radius:var(--r-sm);color:var(--tx-2);font-size:13px;text-decoration:none}
.ni:hover{background:var(--bg-2);color:var(--tx-1)}.ni[aria-current=page]{background:var(--bg-3);color:var(--tx-1)}
.ni svg{width:14px;height:14px;opacity:.8}.ct{margin-left:auto;font:11px var(--mono);color:var(--tx-3)}
.sb h6{margin:12px 8px 4px;font:600 11px var(--sans);letter-spacing:.04em;color:var(--tx-3);text-transform:uppercase}
```

### P9. Top bar  from Vercel + Linear headers
36-44px, breadcrumb on left, view controls (filter, display) center-left, search trigger and live-connection indicator on right. Predictable action placement (Linear's fix).
```html
<header class="tb"><nav class="bc" aria-label="Breadcrumb">...</nav><div class="tools"><button>Filter <kbd>f</kbd></button><button class="srch">Search or jump <kbd>⌘K</kbd></button><span class="live"><i class="dot ok"></i>live</span></div></header>
```
```css
.tb{height:40px;display:flex;align-items:center;gap:12px;padding:0 12px;border-bottom:1px solid var(--bd-0);background:var(--bg-0);position:sticky;top:0;z-index:5}
.tools{margin-left:auto;display:flex;gap:8px;align-items:center}
.tb button{height:26px;padding:0 8px;border-radius:var(--r-sm);border:1px solid var(--bd-1);background:var(--bg-1);color:var(--tx-2);font-size:12px}
.tb button:hover{color:var(--tx-1);border-color:var(--bd-2)}
```
The connection indicator is critical for a live app: dot green=streaming, amber=reconnecting (with "retrying in 4s"), gray=paused.

### P10. Command palette  from Raycast + Linear + Vercel
Centered 640px, input 48px, grouped results (Actions, Machines, Tasks, PRs), selected row bg-3, right side hint (type / shortcut), footer with `↵ open · ⌘↵ new tab · ⇥ actions · esc`.
```html
<div class="cp" role="dialog" aria-label="Command palette">
 <input role="combobox" aria-expanded="true" aria-controls="cp-list" placeholder="Type a command or search…">
 <ul id="cp-list" role="listbox"><li class="grp">Machines</li><li role="option" aria-selected="true"><svg/>mbp-0x1<span class="hint">Machine</span></li></ul>
 <footer><kbd>↵</kbd> open <kbd>⇥</kbd> actions <kbd>esc</kbd> close</footer></div>
```
```css
.cp{width:640px;max-width:calc(100vw - 32px);background:var(--bg-2);border:1px solid var(--bd-2);border-radius:12px;box-shadow:0 16px 48px rgba(0,0,0,.6),0 0 0 1px rgba(255,255,255,.04) inset;overflow:hidden}
.cp input{width:100%;height:48px;padding:0 16px;background:transparent;border:0;border-bottom:1px solid var(--bd-1);color:var(--tx-1);font-size:15px;outline:none}
.cp [role=option]{display:flex;align-items:center;gap:10px;height:36px;padding:0 16px;font-size:13px;color:var(--tx-1)}
.cp [aria-selected=true]{background:var(--bg-3)}.hint{margin-left:auto;font:11px var(--mono);color:var(--tx-3)}
.grp{padding:8px 16px 4px;font:600 11px var(--sans);color:var(--tx-3);text-transform:uppercase;letter-spacing:.04em}
.cp footer{display:flex;gap:12px;padding:8px 16px;border-top:1px solid var(--bd-1);font-size:11px;color:var(--tx-3)}
```
Rules: fuzzy match, recent first when empty, verbs ("Stop task…") alongside nouns, Esc closes, IME-safe Enter (check `isComposing`), "No results" shows suggestions. Also bind `/` to filter and `?` for shortcut sheet.

### P11. Toast  from Vercel/Linear/Sonner style
Bottom-right stack, 360px, auto-dismiss 4s for confirmations only; errors persist; with action ("Undo", "View run").
```html
<div class="toasts" role="region" aria-label="Notifications"><div class="toast" role="status"><i class="dot ok"></i><span>Task <code>run_8f2a</code> completed</span><button>View</button></div></div>
```
```css
.toasts{position:fixed;right:16px;bottom:16px;display:grid;gap:8px;z-index:50}
.toast{display:flex;align-items:center;gap:10px;min-width:280px;max-width:360px;padding:10px 12px;background:var(--bg-2);border:1px solid var(--bd-2);border-radius:var(--r-md);box-shadow:0 8px 24px rgba(0,0,0,.5);font-size:13px;animation:in .18s ease-out}
.toast button{margin-left:auto;color:var(--accent);background:none;border:0;font-size:12px}
@keyframes in{from{opacity:0;translate:0 6px}}@media(prefers-reduced-motion:reduce){.toast{animation:none}}
```
Failure toasts use `role="alert"` and never time out; also log to an inbox so nothing is lost.

### P12. Empty state  from Geist guidance + Linear
Outside the table, one line explaining, one primary action, the CLI equivalent in mono with a copy button. No illustrations.
```html
<section class="empty"><svg class="ic"/><h3>No machines connected</h3><p>Run this on any machine to connect it.</p><pre><code>curl -fsSL https://…/install | sh</code><button>Copy</button></pre><a href="#">Read docs</a></section>
```
```css
.empty{display:grid;justify-items:center;gap:8px;padding:64px 16px;text-align:center;color:var(--tx-2)}
.empty h3{margin:0;font:500 14px var(--sans);color:var(--tx-1)}.empty p{margin:0;font-size:13px}
.empty pre{display:flex;gap:12px;align-items:center;margin:8px 0;padding:8px 12px;background:var(--bg-0);border:1px solid var(--bd-1);border-radius:var(--r-md);font:12px var(--mono);color:var(--tx-1)}
```

### P13. Tabs  from GitHub PR page + Linear 2026
Underline tabs with count chips for page-level; compact segmented for view modes. Active = tx-1 plus 2px underline in accent; counts in mono. Keyboard: `[` `]` or `1-5` switch.
```html
<div role="tablist" class="tabs"><a role="tab" aria-selected="true">Logs</a><a role="tab">Diff <span class="ct">6</span></a><a role="tab">Timeline</a><a role="tab">Cost</a></div>
```
```css
.tabs{display:flex;gap:2px;border-bottom:1px solid var(--bd-0);padding:0 12px}
.tabs [role=tab]{height:36px;display:flex;align-items:center;gap:6px;padding:0 10px;color:var(--tx-2);font-size:13px;position:relative;cursor:pointer}
.tabs [role=tab]:hover{color:var(--tx-1)}.tabs [aria-selected=true]{color:var(--tx-1)}
.tabs [aria-selected=true]::after{content:"";position:absolute;left:8px;right:8px;bottom:-1px;height:2px;background:var(--accent);border-radius:2px}
```

### P14. Kbd hints  from Linear/Raycast
Always show the key next to the action; use real glyphs; chip 18px, mono 11px, 1px border, bottom 2px darker border. Sequence shortcuts (`g t`) like Linear/GitHub for navigation; single keys for list actions (`j k` move, `x` select, `↵` open, `e` stop, `r` rerun).
```html
<button>Stop task <kbd>S</kbd></button> <kbd>⌘</kbd><kbd>K</kbd>
```
```css
kbd{display:inline-flex;align-items:center;justify-content:center;min-width:18px;height:18px;padding:0 5px;border-radius:4px;background:var(--bg-3);border:1px solid var(--bd-2);border-bottom-width:2px;color:var(--tx-2);font:500 11px var(--mono)}
```
Hide hints on touch. Render `⌘` on Mac, `Ctrl` elsewhere. Ship a `?` sheet and put every shortcut in the palette.

### P15. Breadcrumbs  from Vercel/Linear/GitHub
Machine / Task / Step, each segment a link with hover bg, last segment tx-1 and non-link, slash separators in tx-3, ellipsis collapse in middle on narrow, IDs in mono and copyable.
```html
<nav class="bc" aria-label="Breadcrumb"><a>mbp-0x1</a><span>/</span><a>Tasks</a><span>/</span><span aria-current="page"><code>run_8f2a</code></span></nav>
```
```css
.bc{display:flex;align-items:center;gap:4px;font-size:13px;color:var(--tx-2);min-width:0}.bc span{color:var(--tx-3)}
.bc a{padding:2px 6px;border-radius:var(--r-sm);color:inherit;text-decoration:none}.bc a:hover{background:var(--bg-2);color:var(--tx-1)}
.bc [aria-current]{color:var(--tx-1);padding:2px 6px}.bc code{font:12px var(--mono)}
```

---

## 5. Cross-cutting rules observed in the best products

1. One neutral ramp, 8-10 steps, stepped for roles: page, panel, raised, hover, selected, control (Trigger charcoal, Geist gray 1-10).
2. Borders are the main separator, not shadows. Shadows only on floating layers (palette, menus, toasts). Linear and Geist both say draw each line once.
3. Accent is sparing: selection, focus, primary button, links. Status colors carry meaning and nothing else.
4. Tinted status backgrounds (10-20% alpha) with mid-lightness foreground (`#3fb950`, `#f85149`), solid fills only for primary buttons.
5. Distinct icon shape per status (Trigger) plus text; animation only for in-progress (Geist).
6. Mono for machine-readable data; sans for human text; `tabular-nums` everywhere numbers align.
7. Detail in a right side panel/drawer preserving list context (Datadog, Railway, Linear).
8. Failure reason surfaced where the status is (Railway "Build failed.", Inngest retry list).
9. State-aware primary action (Buildkite Retry failures / Rebuild / New build).
10. Saved/shareable views in the URL (Temporal).
11. A contrast dial (Linear contrast variable, Trigger `--theme-contrast`) rather than many themes.
12. Dim navigation, bright content (Linear 2026).

---

## 6. Critique of the installed `ui-ux-pro-max` skill (searched this session)

What was run: `search.py` with `--domain ux` ("live status list agents", "dense table dark", "log viewer", keyboard focus, empty state, toast, loading skeleton, reduced motion, command palette), `--domain chart` ("sparkline status", "time series trend", "real-time"), `--domain color` ("developer dashboard dark", "status semantic"), `--domain style` ("dark developer dashboard"), `--domain typography` ("monospace developer").

Useful and agree:
- Accessibility rules: contrast 4.5:1, visible focus ring, focus not obscured by sticky bars, reduced motion, persistent error messages (errors must not auto-dismiss), reserve space to avoid content jump, atomic live-region messages (`role=status` with a full sentence, not bare numbers). All correct and applied above.
- Chart guidance: do not rely on color alone; provide data-table fallback; pause/resume control for streaming; buffer 60-300s. Good and used in P6.
- Empty-state and "No results shows suggestions". Fine.

Weak or wrong for this product:
- Search coverage is thin: "log viewer" returned 0 results; "dense table dark" returned map/responsive entries; "live status list agents" returned a cart-badge example and a map entry. No ops/devtool row anatomy, density, keyboard-navigation or command-palette guidance of substance. Needs the products above instead.
- Color result "Developer Tool / IDE": bg `#0F172A`, card `#1B2336`, border `#475569`, accent `#22C55E`, "Code dark + run green". This is Tailwind slate with a blue cast; it is the generic AI-dashboard look. `#475569` border on `#0F172A` is a heavy, high-contrast line vs the 2-4 point steps real tools use; green as global accent collides with the success status color (you lose the ability to say "ok" distinctly). Reject accent=green; keep success green as status only.
- Chart result "Streaming Area Chart: pulse `#00FF00`, canvas/WebGL, grid dark": neon green is cyberpunk, saturated, and fatiguing; WebGL is overkill for a few sparklines. Also assumes >= 1 Hz updates while our data (cost, CPU, task counts) updates mostly less than once a minute. Use SVG sparklines with a muted line (`--run`/`--accent`) and highlight only the last point. The skill's own "when not to use: < 1/min" actually argues against it.
- Line chart default `#0080FF` plus red `#FF0000` anomaly and `#FFF3CD` alert band: pure primaries and a light band that blinds on a dark UI. Replace with tokens in section 7 and a 12-16% alpha band.
- Style result for "dark developer dashboard": top hit Cyberpunk UI (neon, scanlines, glitch, text-shadow glow). Second: OLED black `#000000/#121212/#0A0E27`. Both conflict with "calm". Pure black plus midnight blue loses layer separation and smears on OLED scrolling. Take instead: neutral dark with tiny luminance steps (Trigger/Geist).
- Typography result "Terminal CLI Monospace": all-mono UI with "strict sizes 12/14/16pt only" and "line height 1.2x". Mono for everything harms scanability of prose (agent chat, PR descriptions) and 1.2 line-height is too tight for logs (use 1.5, 18px on 12px). Use sans for UI and prose, mono for data. Also "pt" vs "px" confusion.
- Skill rule "body 16px, min touch 44px" (high priority) conflicts with a keyboard-first desktop dense tool. Apply 44px targets only on touch/mobile breakpoints; desktop controls 26-32px, body 13px is standard (Trigger 12/13, Primer 14, Supabase 13).
- "Toast auto-dismiss 3-5s" fine for confirmations only; skill itself flags errors need persistence. Keep both.

Net: use the skill for the accessibility/UX checklist, not for aesthetics or chart/color picks.

---

## 7. Anti-patterns (seen in the skill's output and in weaker dashboards)

1. Neon accent on black (cyberpunk), text glow, scanlines. Not calm, fatiguing in long sessions.
2. Pure `#000` page with `#fff` text. Halation; use `#0b0c0f` and `#e8eaed` (Linear and Geist both avoid pure white text).
3. Heavy 1px lines in `#475569`-class slate everywhere; borders brighter than needed. Use 1-2 steps above surface or 8-12% alpha.
4. Dark-blue "Tailwind slate + indigo gradient" default. Reads generic; use near-neutral ramp with at most a 1-2% hue tint.
5. Status by color only. Always icon shape plus text (Trigger, Geist).
6. Spinners and pulsing on every row. Animate only the active state; static on terminal; pause under reduced motion.
7. Card grid for lists of >20 things. Rows beat cards for scan and sort; cards only for machines (few, rich).
8. 16px body, 44px rows, big headings in app chrome. Wastes density.
9. All-mono interface, including prose and chat.
10. Zebra stripes plus borders plus hover plus selection fighting. Use border-bottom, hover bg, selected accent bar only.
11. Toast for failures that vanish; modal for everything (use side panel/popover).
12. Skeletons that shift layout; spinners over whole pages. Reserve row heights; stream rows in.
13. Placeholder-only filters; no URL state for filters/selected row (breaks sharing and back button).
14. Gradients, glassmorphism blur panels, drop shadows on inline cards (Linear: depth from alpha steps + hairlines).
15. Tertiary text below 4.5:1 carrying real data (Trigger's `#5f6570` on `#121317` is roughly 3.3:1 and our `#565c66` is 2.9:1; fine only for disabled/decorative).
16. Streaming logs auto-scrolling while the user is reading; no "follow" toggle.
17. Relative-only time with no absolute on hover; times without timezone control (Temporal offers UTC/Local/Relative).

---

## 8. Recommended spec: "dark dev dashboard" for our app

Principles: calm, dense, fast, keyboard-first. Nav recedes, task content leads. One neutral ramp. Status by shape+color+label. Mono for data.

### 8.1 Tokens
```css
:root{
  color-scheme:dark;
  /* neutral ramp (hue ~225, chroma tiny; steps ~2-4 L points) */
  --bg-0:#0b0c0f;  /* app canvas, sidebar, log well */
  --bg-1:#101216;  /* panels, cards */
  --bg-2:#15181d;  /* raised: hover, menus, palette, toasts */
  --bg-3:#1b1f26;  /* selected, control fill, kbd */
  --bg-4:#252a33;  /* control hover */
  --bd-0:#1b1e24;  /* hairline dividers inside surfaces */
  --bd-1:#262a31;  /* panel/card borders */
  --bd-2:#363b44;  /* hover/strong, inputs */
  /* text (contrast on bg-0 / bg-2): */
  --tx-1:#e8eaed;  /* 16.2 / 14.8 */
  --tx-2:#a0a6b0;  /* 8.0 / 7.3 */
  --tx-3:#7d8590;  /* 5.2 / 4.8, still AA; use for meta only */
  --tx-4:#565c66;  /* 2.9, disabled/decorative only */
  /* accent: one calm periwinkle, interactive only */
  --accent:#8b93ff;       /* 7.2 on bg-0 */
  --accent-solid:#5b63e6; /* button fill, white text >= 4.5 */
  /* status */
  --ok:#3fb950; --run:#58a6ff; --warn:#d29922; --err:#ff6b63; --done:#ab7df8; --idle:#8b949e;
  /* tints = color-mix(in srgb, var(--x) 14%, transparent); border tint 28% */
  --diff-add:rgba(46,160,67,.15); --diff-add-w:rgba(46,160,67,.40);
  --diff-del:rgba(248,81,73,.15); --diff-del-w:rgba(248,81,73,.40);
  /* shape */
  --r-sm:4px; --r-md:6px; --r-lg:10px; --r-pop:12px;
  /* type */
  --sans:"Geist","Inter",ui-sans-serif,system-ui,-apple-system,"Segoe UI",sans-serif;
  --mono:"Geist Mono","JetBrains Mono",ui-monospace,"SF Mono",Menlo,Consolas,monospace;
}
```
Why these: derived from Trigger.dev (`#121317` family) and Geist (`#0a0a0a`) steps, statuses from Primer (`#3fb950/#4493f8/#d29922/#f85149/#ab7df8`) which are proven on dark and checked above for contrast (all >= 6.3:1 on bg-0 and >= 5.9 on bg-2). Accent is periwinkle (Linear indigo / Trigger lavender family) so it never competes with green/red. A contrast dial: expose `--contrast: 0..1` mixing each step toward its neighbor (Trigger `color-mix` pattern) rather than shipping many themes. Provide light theme later via same ramp names.

### 8.2 Type
| Role | Size / lh / weight | Font |
|---|---|---|
| Page title | 20 / 28 / 600 | sans |
| Section heading | 14 / 20 / 600 | sans |
| UI label, control | 13 / 20 / 500 | sans |
| Body, chat, PR text | 14 / 22 / 400 | sans |
| Table cell (text) | 13 / 20 | sans |
| Data cell: id, hash, path, cost, duration | 12 / 18 / 400 | mono, tabular-nums |
| Log line | 12 / 18 | mono |
| Meta, caption, counts | 11-12 / 16 | sans or mono |
| Kbd | 11 / 1 / 500 | mono |
Weights 400/500/600 only. Mono is one step smaller than adjacent sans (Geist rule). Inline code 12px beside 13px (Supabase). Number columns right-aligned with `font-variant-numeric: tabular-nums`. Turn on slashed/dotted zero in mono (`font-feature-settings:"zero"`) so 0 vs O in ids is unambiguous.

### 8.3 Layout
- Shell: left sidebar 232px (resize 200-320, `[` toggles, collapses to 48px rail), top bar 40px, content area. Sidebar `--bg-0` with `--tx-2` nav text, content `--bg-1`/`--bg-0` mix: canvas bg-0, tables/panels bg-1.
- Content max-width: lists/logs/diffs full width; settings/forms 720px; chat transcript column 760px centered with composer pinned.
- Right inspector panel (resizable 360-720px, default 480): opens on row Enter/click, URL-addressable (`?run=…`), Esc closes. Never a modal for run detail.
- Home = 3 regions: Machines strip (cards, live), Running/queued tasks (rows), Needs attention (failed runs, PRs awaiting review, budget warnings). Costs as a thin summary row with 7d sparkline, drill down to Costs.
- Task detail tabs: Overview, Logs, Diff, Timeline, Cost, Chat. Agent chat as a right-hand dock or tab, composer `Cmd+Enter` to send (offer Enter-to-send preference, like Linear).
- Density: rows 36px default (toggle 32 compact / 44 comfortable), cell padding 0 12px, icon 14-16px, gap 8-12px. 4px base unit.

### 8.4 Status vocabulary (same everywhere: tasks, machines, PR checks)
| State | Icon | Color | Motion |
|---|---|---|---|
| Running | spinner ring | `--run` | rotate 0.8s |
| Queued / Pending | clock or stack | `--idle` | none |
| Waiting (on human/tool) | hourglass or pause-circle | `--warn` | none |
| Retrying | circular arrows | `--run` | none |
| Succeeded | check-circle | `--ok` | none |
| Failed | x-circle | `--err` | none |
| Timed out / Crashed | clock-x / flame | `--err` | none |
| Canceled | slash-circle | `--idle` | none |
| Machine online | filled dot | `--ok` | 3px halo, static |
| Machine busy | filled dot | `--run` | none |
| Machine stale (no heartbeat >30s) | hollow dot | `--warn` | none |
| Machine offline | hollow dot | `--idle` | none |
| PR open / draft / merged / closed | pull-request / dashed / merge / x | `--ok` / `--idle` / `--done` / `--err` | none |
Always paired with text label in detail views and `aria-label` everywhere. The global "live" indicator shows connection state.

### 8.5 Interaction
- Keyboard: `Cmd/Ctrl+K` palette; `/` focus filter; `j/k` move row; `Enter` open inspector; `Esc` close/blur; `x` select; `s` stop; `r` rerun; `c` copy id; `g` then `m|t|p|h|l|$` jump to Machines/Tasks/PRs/History/Logs/Costs; `[`/`]` sidebar and tab; `f` follow logs; `?` shortcut sheet. Every action visible in the palette with its key.
- Focus ring: 2px `--accent`, offset -2px inside rows, 2px offset elsewhere; never removed. Hover = bg-2; active = bg-3; selected = bg-3 + 2px accent bar. Hover-only affordances (row actions) also appear on focus-within.
- Motion: 120-180ms ease-out for popovers/toasts/panels (opacity + 6px translate); none on row hover; all disabled under `prefers-reduced-motion`.
- Live updates: new rows insert with 1s highlight fade (bg `--run` 10% to transparent); don't reorder rows under the cursor, queue a "N updates" pill instead; timestamps tick via one shared timer.
- Time: relative by default, absolute + timezone on hover, global UTC/Local toggle (Temporal).
- Copy: every id/hash/path is click-to-copy with a toast-free inline "copied" check.
- Filters and selected row live in the URL; saved views (Temporal) for "My failures", "This machine", "Today's cost".
- Empty states, errors and loading follow P12; skeleton rows reserve 36px.
- Charts: SVG, 1.5px strokes, no gridlines except 2-3 faint `--bd-0` ticks, last point labeled, budget as dashed `--warn` line; series colors from `--run`, `--accent`, `--done`, `--warn` with distinct dash patterns (never hue only); table fallback behind a "data" toggle.
- Accessibility: AA contrast verified above; logs `role=log aria-live=off` with separate status announcement; focus never hidden by sticky headers (`scroll-padding-top: 48px`); targets >= 44px only on touch.

### 8.6 What to copy from whom (one line each)
- Token contract and 10-step semantic: Geist. Dark neutral ramp and status/log/env tokens: Trigger.dev. Three-tier status (bg/border/fg): Inngest. Diff alpha recipe and merged/open colors: GitHub Primer. Dimmed nav, fewer separators, "earn attention": Linear. Failure on card: Railway. Timeline/Compact/JSON + saved views in URL: Temporal. Palette footer and tinted status chips: Raycast. Alpha-of-text borders: Grafana. Commands as blocks, parallel agent list: Warp. Contrast dial: Linear + Trigger.

### 8.7 Open items to verify before build
- Check live Linear/Vercel/Railway apps for real sidebar widths and row heights (all [B] here).
- Test the neutral ramp on a cheap IPS panel and in a bright room; step bg-1/bg-2 may need +1 L point.
- Choose font licensing: Geist Sans/Mono are OFL; Inter OFL; Berkeley Mono is paid (do not use).
- Decide agent-chat visual treatment (not covered by researched products except Warp/Railway agent panel).

---

## 9. Source list
- Geist: https://vercel.com/geist/colors , /typography , /status-dot , /table ; CSS chunk under vercel.com/vc-ap-b3331f/_next/static
- Vercel nav: https://vercel.com/changelog/new-dashboard-navigation-available , https://vercel.com/changelog/dashboard-navigation-redesign-rollout
- Linear: https://linear.app/now/behind-the-latest-design-refresh , https://linear.app/changelog/2026-03-12-ui-refresh , https://linear.app/now/how-we-redesigned-the-linear-ui ; third-party tokens https://cdn.jsdelivr.net/npm/oh-my-opencode@4.18.2/dist/skills/frontend/references/design/linear.app.md
- Railway: https://railway.com/changelog/2025-12-05-smart-canvas.md , https://docs.railway.com/overview/the-basics , railway.com CSS
- Supabase: https://github.com/supabase/supabase (packages/ui/build/css/themes/dark.css, apps/design-system/content/docs/color-usage.mdx, typography.mdx)
- Grafana: https://github.com/grafana/grafana/tree/main/packages/grafana-data/src/themes (createColors.ts, palette.ts)
- Datadog: https://www.datadoghq.com/blog/introducing-datadog-darkmode.md , https://docs.datadoghq.com/logs/explorer/side_panel/ , https://www.datadoghq.com/blog/engineering/druids-the-design-system-that-powers-datadog.md
- Cloudflare Kumo: https://github.com/cloudflare/kumo (packages/kumo/src/styles/theme-kumo.css); https://blog.cloudflare.com/dark-mode/
- GitHub Primer: https://unpkg.com/@primer/primitives@9.0.3/dist/css/functional/themes/dark.css , https://primer.style/product/primitives/color/ ; https://docs.github.com/en/actions/how-tos/monitor-workflows/use-workflow-run-logs
- Buildkite: https://buildkite.com/docs/pipelines/dashboard-walkthrough
- Temporal: https://docs.temporal.io/web-ui ; https://github.com/temporalio/ui (src/lib/theme/io/themes)
- Inngest: https://github.com/inngest/inngest (ui/packages/components/src/AppRoot/tokens.css, globals.css); https://www.inngest.com/docs/platform/monitor/inspecting-function-runs
- Trigger.dev: https://github.com/triggerdotdev/trigger.dev (apps/webapp/app/tailwind.css, components/runs/v3/TaskRunStatus.tsx, components/logs/LogsTable.tsx, components/primitives/Table.tsx); https://trigger.dev/docs/runs
- Warp: https://docs.warp.dev/agents/ (agent modality, using agents)
- Raycast, Resend, Render, Fly, PlanetScale, Neon, Sentry, PostHog, CircleCI, Buildkite, Warp: marketing-site CSS read directly (labelled [S]).
- Skill: `~/.claude/skills/ui-ux-pro-max` (`SKILL.md`, `scripts/search.py`).
