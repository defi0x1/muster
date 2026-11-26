# Mesh Design System Spec (v1)

Product: Concierge chat + workers + tasks/PRs. Audience: developers. Target feel: Linear / Vercel / GitHub density, calm neutral surfaces, one accent, color reserved for status.
Contrast ratios below were computed (WCAG 2.x relative luminance), not estimated.

Research basis: ui-ux-pro-max queries (style, color, typography, ux, chart, icons) + web (Linear 2024/2026 refresh posts, Vercel Geist, GitHub Primer, Raycast/cmdk, Warp docs). Conventions adopted are listed in section 9.

---
## 1. Design principles (8)

1. **Status first, decoration never.** Hue is spent only on the six statuses + one accent. Everything else is neutral gray. A user scanning Home must answer "does anything need me?" in under 2 seconds.
2. **Needs-you outranks everything.** "Needs you" is the only status that gets a filled count badge in nav, top-of-list sort priority, and a banner on Home. Failed is second.
3. **Never color alone.** Every status = color + distinct glyph + text label (WCAG 1.4.1). Glyph shapes differ: ring-dot, triangle, spinner, check, moon, slash-circle.
4. **Dense but breathable: 32px rows, 13px text, 4px grid.** Lists are tables of facts (repo, branch, machine, age), not cards of prose. Cards only for machines and wizard steps.
5. **Borders over shadows.** 1px hairlines separate surfaces; shadow only for things that float (popover, modal, toast). Dark mode uses lighter surface steps, not shadows.
6. **Git facts in monospace.** Branches, SHAs, paths, PR numbers, commands, durations use the mono face with tabular numerals; prose uses sans. This single rule makes the app read as a dev tool.
7. **Everything live feels live, honestly.** Working = animated indicator + elapsed timer; stale/offline = frozen with "last seen 4m ago". Never animate things that are not in progress.
8. **Keyboard is a first-class input.** Cmd+K palette, `g t` / `g m` go-to, `j/k` list nav, visible 2px focus rings; every hover action also exists on focus and in a menu.

---
## 2. Color tokens

Neutral = zinc-derived. Accent = indigo (distinct from the "working" blue by being used only on interactive/brand elements and having a purple lean; working is always paired with a spinner glyph). Theme switch: `:root` = light, `[data-theme=dark]` and `@media (prefers-color-scheme: dark)` (when no explicit theme) = dark.

### 2.1 Surfaces, text, borders

| Token | Light | Dark | Notes |
|---|---|---|---|
| `--bg-canvas` (app background) | #FAFAFA | #0B0B0D | |
| `--bg-surface` (cards, panels, sidebar content) | #FFFFFF | #141417 | |
| `--bg-sunken` (inputs wells, code, table header) | #F4F4F5 | #0F0F11 | |
| `--bg-raised` (popover, modal, menu) | #FFFFFF | #1B1B1F | + shadow in light, + 1px border in dark |
| `--bg-hover` (row/button hover) | #F4F4F5 | #1B1B1F | |
| `--bg-active` (pressed / selected row) | #EBEBEE | #232328 | |
| `--bg-overlay` (modal scrim) | rgba(9,9,11,.40) | rgba(0,0,0,.60) | |
| `--text-1` primary | #18181B | #F4F4F5 | |
| `--text-2` secondary | #52525B | #A1A1AA | |
| `--text-3` tertiary / placeholder-adjacent meta | #71717A | #8A8A93 | min allowed for real text |
| `--text-disabled` | #A1A1AA | #52525B | exempt (disabled), never for info |
| `--border-1` hairline (dividers, card) | #E4E4E7 | #2A2A30 | decorative |
| `--border-2` stronger (hover, table header) | #D4D4D8 | #3F3F46 | decorative |
| `--border-control` (input/checkbox/toggle-off edge) | #8B8B94 | #6B6B75 | needs 3:1 (WCAG 1.4.11): 3.38 / 3.49 on surface |
| `--focus-ring` | #4F46E5 | #818CF8 | 2px + 2px offset, 6.29 / 6.16 |
| `--accent` | #4F46E5 | #818CF8 | |
| `--accent-hover` | #4338CA | #A5B4FC | |
| `--accent-bg` (selected nav item, subtle) | #EEF2FF | #1E1F3A | |
| `--on-accent` (text on filled accent) | #FFFFFF | #0B0B0D | 6.29 / 6.59 |

### 2.2 Text contrast on surfaces (measured)

| Pair | Light (canvas / surface / sunken) | Dark (canvas / surface / sunken / raised) |
|---|---|---|
| text-1 | 16.97 / 17.72 / 16.12 | 17.89 / 16.73 / 17.42 / 15.62 |
| text-2 | 7.41 / 7.73 / 7.03 | 7.67 / 7.17 / 7.47 / 6.70 |
| text-3 | 4.63 / 4.83 / **4.40** | 5.75 / 5.37 / 5.60 / 5.02 |
| accent text/link | 6.02 / 6.29 / 5.72 | 6.59 / 6.16 / 6.42 / 5.76 |

Rule: `--text-3` on `--bg-sunken` in light is 4.40 (fails 4.5). Do not put text-3 on sunken in light; use text-2 there. (Dark passes everywhere.)

### 2.3 Status colors (the six)

Each status has: `--st-X` (glyph/dot/bar fill; also text on plain surface), `--st-X-bg` (pill tint), `--st-X-text` (text on the tint). Light pill tint = status color at 10% over white; dark = 14% over #141417.

| Status | Meaning | Glyph (non-color cue) | Light `--st-X` | on surface | Light `-bg` | Light `-text` | on tint | Dark `--st-X` | on surface | Dark `-bg` | Dark `-text` | on tint |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| needs | needs you (blocked on human) | ring + dot, pulses subtly | #B45309 | 5.02 | #F8EEE6 | #92400E | 6.20 | #FBBF24 | 11.01 | #342C19 | #FBBF24 | 8.27 |
| failed | task/PR failed | triangle-alert | #C62828 | 5.62 | #F9EAEA | #B91C1C | 5.54 | #F87171 | 6.65 | #342124 | #F87171 | 5.47 |
| working | agent running | spinner arc | #2563EB | 5.17 | #E9EFFD | #1D4ED8 | 5.82 | #60A5FA | 7.23 | #1F2837 | #60A5FA | 5.83 |
| ready | PR ready / idle & healthy | check-circle | #15803D | 5.02 | #E8F2EC | #166534 | 6.23 | #4ADE80 | 10.55 | #1C3026 | #4ADE80 | 8.03 |
| asleep | machine asleep / paused | moon | #6D28D9 | 7.10 | #F0EAFB | #5B21B6 | 7.64 | #A78BFA | 6.76 | #292537 | #A78BFA | 5.46 |
| offline | unreachable | circle-slash | #71717A | 4.83 | #F1F1F2 | #52525B | 6.85 | #8A8A93 | 5.37 | #252528 | #8A8A93 | 4.47* |

Notes: *Dark offline text on tint is 4.47; use `--text-2` #A1A1AA on #252528 for the pill label (passes ~6) while keeping the glyph at #8A8A93. Dark needs-you tint on a canvas-level row is fine as well (>8).
Filled-solid usage (count badge, destructive button): white on #C62828 = 5.62; white on #15803D = 5.02; dark mode uses `--bg-canvas` text on the dark status color (all >6.6).
Semantic aliases: `--danger` = `--st-failed`; `--success` = `--st-ready`; `--warning` = `--st-needs`; `--info` = `--st-working`.

### 2.4 Diff & terminal

| Token | Light | Dark |
|---|---|---|
| `--diff-add-bg` / `-text` | #E6F6EA / #116329 (6.60) | #162F22 / #86EFAC (10.22) |
| `--diff-add-line-bg` (gutter) | #CCEBD4 | #1F4A33 |
| `--diff-del-bg` / `-text` | #FDECEC / #9F1C1C (6.92) | #351B1E / #FCA5A5 (8.34) |
| `--diff-del-line-bg` (gutter) | #F9CFCF | #5A2A2F |
| `--diff-hunk-bg` / text | #EEF2FF / #4338CA | #1E1F3A / #A5B4FC |
| `--term-bg` / `--term-fg` | #18181B / #E4E4E7 (13.96) | #0A0A0C / #D4D4D8 (13.38) |
| `--term-dim` | #A1A1AA | #8A8A93 |
| syntax (term + code): keyword / string / number / comment | #C4B5FD / #86EFAC / #FCD34D / #8A8A93 on term-bg (all >=5.5) | same |

Terminal block is dark in both themes (convention: Vercel/GitHub log views, Warp blocks).

### 2.5 Chart palette (time series)
Series: `--chart-1` #4F46E5/#818CF8 (tasks), `--chart-2` #15803D/#4ADE80 (merged), `--chart-3` #C62828/#F87171 (failed). Max 3 series in the app; distinguish by solid / dashed / dotted + direct end-labels (skill: never hue alone). Gridlines `--border-1`; axis labels 11px `--text-3`. Area fill 12% alpha. Wrap in a visible-table fallback ("View as table").

---
## 3. Type scale

Fonts (both Google Fonts): **Inter** (UI; weights 400, 500, 600; enable `font-feature-settings: "cv11","ss01","tnum"` only for numerics) and **JetBrains Mono** (code, git facts; weights 400, 500). Import: `https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap`. Fallbacks: `--font-sans: Inter, -apple-system, "SF Pro Text", system-ui, sans-serif`; `--font-mono: "JetBrains Mono", ui-monospace, "SF Mono", Menlo, monospace`. Worker app on macOS may use `-apple-system` first for native feel.

| Token | Size / line-height | Weight | Tracking | Use |
|---|---|---|---|---|
| `--t-display` | 28/36 | 600 | -0.02em | Empty-state hero, wizard title |
| `--t-title` | 20/28 | 600 | -0.015em | Page title |
| `--t-heading` | 15/22 | 600 | -0.005em | Section/card title, modal title |
| `--t-body` | 14/22 | 400 | 0 | Chat messages, descriptions |
| `--t-ui` | 13/20 | 400/500 | 0 | Default UI: rows, buttons, inputs, nav (the workhorse) |
| `--t-small` | 12/16 | 400/500 | 0.005em | Meta, timestamps, pill labels, helper text |
| `--t-micro` | 11/14 | 500 | 0.04em, uppercase | Section labels in sidebar, table headers (use sparingly; min 11px) |
| `--t-code` | 12.5/20 | 400 | 0 | Diff, terminal, inline code (mono) |
| `--t-code-sm` | 12/16 | 500 | 0 | Branch/SHA chips (mono) |

Rules: body min 13px except meta (12) and micro (11, uppercase only). Numerals in tables/timers: `font-variant-numeric: tabular-nums`. Chat message measure max 72ch. Do not use weight 700. (Skill's JetBrains-only 12/14/16pt "strict" note is for a hacker aesthetic; rejected.)

---
## 4. Spacing, radius, border, elevation

- **Base unit 4px.** `--s-1:4  --s-2:8  --s-3:12  --s-4:16  --s-5:20  --s-6:24  --s-8:32  --s-10:40  --s-12:48  --s-16:64`.
- **Layout:** sidebar `--sidebar-w: 232px` (collapsed 56px); top bar `--topbar-h: 48px`; content max-width 1200px (lists full-width); chat column 720px; right overview rail on Home 360px; page gutter 24px (16px <640px).
- **Control heights:** `--h-xs:24  --h-sm:28  --h-md:32 (default)  --h-lg:40` (touch/primary CTAs, wizard). Row heights: `--row-h: 36px` (list rows), `--row-h-compact: 28px`. Pointer-coarse: controls grow to 40px+ hit area (44px for mobile nav) via padding, not visual size.
- **Radius:** `--r-xs:4` (chips, kbd) `--r-sm:6` (buttons, inputs, rows, menu items) `--r-md:8` (cards, popovers) `--r-lg:12` (modal, large panels) `--r-full:9999` (pills, avatars, toggle). Nested radius = outer minus padding.
- **Borders:** 1px `--border-1` everywhere; table/section dividers 1px; selected row = `--accent-bg` + 2px inset left bar `--accent` (no radius on left bar side). Focus = `outline: 2px solid var(--focus-ring); outline-offset: 2px`. Never remove outlines.
- **Elevation (shadows only for floating):**
  - `--shadow-0`: none (cards, sidebar).
  - `--shadow-1` (popover/menu/dropdown): `0 4px 12px rgba(9,9,11,.08), 0 0 0 1px var(--border-1)`; dark: `0 8px 24px rgba(0,0,0,.5), 0 0 0 1px var(--border-2)`.
  - `--shadow-2` (modal/command palette): `0 16px 48px rgba(9,9,11,.16), 0 0 0 1px var(--border-1)`; dark `0 24px 64px rgba(0,0,0,.6), 0 0 0 1px var(--border-2)`.
  - `--shadow-toast`: same as shadow-1.
- **Z-index:** sidebar 10, topbar 20, popover 40, modal 50, toast 60.

---
## 5. Components

Common: `transition: background-color, border-color, color, box-shadow var(--dur-fast) var(--ease-out)`. Disabled = `--text-disabled`, `cursor:not-allowed`, no hover, `aria-disabled`. All have `:focus-visible` ring (section 4).

**Buttons** (h 32, padding 0 12, radius 6, `--t-ui` weight 500, gap 6 with 16px icon)
- Primary: bg `--accent`, text `--on-accent`. Hover `--accent-hover`. Active: darken 6% + translateY(0) (no movement). Disabled: bg `--bg-active`, text disabled.
- Secondary: bg `--bg-surface`, 1px `--border-2`, text-1. Hover bg `--bg-hover`. Active `--bg-active`.
- Ghost: transparent, text-2; hover bg `--bg-hover` + text-1.
- Danger: bg `--st-failed` (light) / outline version in dark; text white (5.62) / `--bg-canvas`.
- Loading: replace label width-stably with 14px spinner, `aria-busy=true`, disabled click. Icon-only: 32x32, requires `aria-label` + tooltip. Sizes sm 28 / lg 40.

**Inputs / textarea / select** (h 32, padding 0 10, radius 6, bg `--bg-surface`, border `--border-control`, text `--t-ui`)
- Hover border `--text-3`. Focus: border `--accent` + ring 2px `--focus-ring` @ 30% alpha plus outline. Error: border `--st-failed`, helper text below with alert icon (never placeholder-only labels; visible label above, 12px/500 text-2). Disabled bg `--bg-sunken`. Placeholder `--text-3`. Mono variant for URLs/tokens/paths. Preserve input after failed submit.
- Chat composer: textarea auto-grow 1-8 lines, radius 12, border-1 -> accent on focus, Enter send / Shift+Enter newline, send button 32px at bottom-right, attached chips above.

**Chips / badges**: h 20, padding 0 6, radius 4, `--t-small` 500, bg `--bg-sunken`, 1px `--border-1`, text-2. Mono variant (branch, SHA, `#142`) uses `--t-code-sm`. Removable chip has x button (24px hit). Count badge: min-width 18, h 18, radius full, bg `--st-needs` solid (light text white 5.02 on #B45309; dark text canvas on #FBBF24 11.8).

**Status pill**: h 22, padding 0 8 0 6, radius full, bg `--st-X-bg`, text `--st-X-text`, `--t-small` 500, 12px glyph in `--st-X` + label ("Needs you", "Failed", "Working", "Ready", "Asleep", "Offline"). No border. Compact variant: glyph-only 16px with tooltip + `aria-label` (used in dense tables/sidebar; never color-dot-only). Working glyph rotates 0.9s linear; needs-you dot pulses (opacity .5 to 1, 2s) and stops under reduced motion. States: static (not interactive); if clickable (filter) hover bg darkens 4%, focus ring, `aria-pressed`.

**Cards** (bg surface, 1px border-1, radius 8, padding 16, shadow none): hover (only if clickable) border `--border-2` + bg `--bg-hover` 0 to 3%; active bg-active; focus ring; selected border `--accent`. Machine card: header (name 15/600 + status pill), mono meta (host, OS, last seen), 2 meters (CPU, mem), running-task line, footer actions. Min width 280, grid `repeat(auto-fill,minmax(280px,1fr))`, gap 12.

**List rows** (h 36, padding 0 12, border-bottom 1px border-1, radius 0 inside a bordered container with radius 8): columns [status glyph 16] [title 13/500 text-1, truncate] [mono meta text-3 12] [right: age, avatar]. Hover bg `--bg-hover` + reveal row actions (also on focus-within). Selected `--accent-bg` + 2px left bar. Active (pressed) `--bg-active`. Keyboard: `j/k` moves a visible focus row (ring inset). Unread/needs-you rows: title weight 600 + glyph filled. Group headers 28px `--t-micro` sticky.

**Tables** (Machines, history): header 32px sticky, `--bg-sunken`, `--t-micro`, text-2 (use text-2 not text-3 on sunken in light); cells 36px, padding 0 12, numerics right-aligned tabular-nums; sortable header = button with chevron + `aria-sort`; row hover as list rows; zebra off; horizontal scroll wrapper on narrow screens, first column sticky.

**Tabs** (underline style, h 36, `--t-ui` 500): inactive text-2, hover text-1, active text-1 + 2px bottom bar `--accent`, container 1px bottom border-1; count suffix in chip. Focus ring on tab; arrow keys move, `role=tablist`. Disabled text-disabled.

**Segmented control** (h 28, radius 6, bg `--bg-sunken`, padding 2; items radius 4, `--t-ui`): inactive text-2; hover text-1; active bg `--bg-surface` + 1px border-1 + `--shadow-0` (light: add 0 1px 2px rgba(0,0,0,.06)); focus ring on the group item; `role=radiogroup`, arrows move. Used for Light/Dark/System, List/Board, Conversation/Changes/Files if compact.

**Sidebar nav** (232px, bg `--bg-canvas` with right 1px border-1; items h 28, padding 0 8, radius 6, 16px icon stroke 1.5, label `--t-ui` 500 text-2): hover bg `--bg-hover` text-1; active bg `--bg-active` (or `--accent-bg`) text-1 icon `--accent`; trailing count/needs badge; section labels `--t-micro`; machine list shows live status glyph per machine; workspace/user switcher at top (h 40), settings + theme + help at bottom. Collapsed 56px: icons only + tooltips. Mobile: slide-over drawer (focus-trapped), not bottom nav (>5 destinations).

**Top bar** (h 48, bg `--bg-canvas`, bottom border-1, padding 0 16): breadcrumb/title left (`--t-heading`), Cmd+K search field center-right (h 28, shows `kbd` hint, opens palette), global status summary chip ("2 need you") + primary action ("New task") right. Sticky; on scroll no shadow, just border.

**Command palette** (modal, 560px, radius 12, shadow-2): input 48px no border; results rows 36px radius 6 with icon + label + kbd hint; selected = bg-active; group labels micro; footer hint row (arrows, enter, esc). `role=combobox/listbox`, focus returns to opener.

**Modal** (width 480 default / 640 wizard, radius 12, padding 24, shadow-2, scrim `--bg-overlay`): title `--t-heading`, body, footer right-aligned (secondary left of primary), X button 28px. Open: fade+scale .98->1, 160ms; Esc closes, focus trapped, initial focus on first field/primary, return focus on close, `aria-modal`, `aria-labelledby`. Destructive confirm: primary is danger, requires typing name for machine removal.

**Toast** (bottom-right, 360px, bg raised, 1px border-2, shadow-toast, radius 8, padding 12): left status glyph, title 13/500 + optional body 12 text-2, action link, close X. Auto-dismiss 5s (errors 8s, hover/focus pauses; "needs you" events persist as inline notifications, not toasts). `role=status` (`alert` for errors), max 3 stacked, enter slide-up 8px + fade 200ms.

**Toggle** (36x20 track, radius full, thumb 16px white): off track `--border-control`, on track `--accent`; hover track +6%; focus ring; disabled 50% opacity; thumb transition 120ms transform. `role=switch`, label to the left/right is clickable; label states the setting not the state. Hit area padded to 44x28 on coarse pointers.

**Progress bar** (h 4 default / 6 lg, radius full, track `--bg-active`, fill `--accent`; fill color follows status: working blue, failed red, ready green): determinate with `role=progressbar` + valuenow; indeterminate = 40% bar sliding 1.4s linear (static striped under reduced motion). Step progress in the wizard = numbered dots with labels, not a bar.

**Meters** (CPU/mem/disk; h 6, radius full, track `--bg-active`): fill `--accent` below 70%, `--st-needs` 70-90%, `--st-failed` >90% + numeric value `12px mono` always shown; sparkline variant 24px tall, 60 points, stroke 1.5px `--text-2`, last point dot. Provide `aria-label="CPU 42%"`.

**Code / terminal block** (bg `--term-bg`, fg `--term-fg`, radius 8, 1px border `--border-1`/#27272A, `--t-code`): header 32px (title mono, status pill, copy button, wrap/follow toggles); body padding 12, max-height 360 with scroll; prompt `$` in `--term-dim`; ANSI colors mapped to syntax set; line numbers optional; "Follow" pins to bottom when running with a blinking caret (stops under reduced motion). Copy button gets toast-less inline "Copied" 1.5s. Selection color accent @ 35%.

**Diff block**: file header 36px (path mono, +N/-M counts, collapse chevron, viewed checkbox), then rows: gutter 2 x 48px line numbers (text-3), 16px sign col, code `--t-code`; add rows `--diff-add-bg` with gutter `--diff-add-line-bg`; del likewise; hunk header row `--diff-hunk-*`; word-level highlight uses `-line-bg` color. Sign characters (+/-) always shown (not color alone). Unified default, split toggle in segmented control; collapsed unchanged context rows ("Show 24 lines"). Horizontal scroll, no wrap by default.

**Empty state**: centered in container, max 360px; 40px outline icon in `--text-3` inside 64px `--bg-sunken` circle, title `--t-heading`, one-sentence cause/benefit `--t-ui` text-2, one primary action + optional secondary link (and, for developers, a copyable CLI/command snippet). Distinct variants: first-run (action), filtered-no-results (clear filters), error (retry), nothing-needs-you ("All clear", positive tone, ready glyph).

**Skeleton / loading**: shapes match final layout (row skeleton 36px with 16px circle + 2 bars), bg `--bg-sunken`, shimmer gradient 1.4s (disabled under reduced motion; becomes static); show only after 200ms delay and keep at least 400ms to avoid flash; container `aria-busy=true`. Spinners only for button/inline waits (<~1s ops). Streaming chat: 3-dot typing indicator + live "Concierge is delegating to <machine>" status line.

**Error banner** (inline, full-width of container, radius 8, bg `--st-failed-bg`, 1px border `--st-failed` @ 30%, padding 12 16): alert-triangle glyph, title 13/600 `--st-failed-text`, body 13 text-1, actions (Retry / View logs / Dismiss); `role=alert` only when appearing dynamically; variants for needs-you (amber) and info (blue) share the structure. Persistent until resolved (not a toast).

State matrix summary (apply to every interactive element): default / hover (bg step +1 or border-2) / active (bg step +2) / focus-visible (2px ring, offset 2) / disabled (text-disabled, no pointer, still readable) / loading (aria-busy) / selected (`--accent-bg` + accent bar or border).

---
## 6. Iconography

**Set: Lucide** (ISC licence, 24x24 grid, 2px stroke native, SVG paths copy-pasteable, tree-shakable). Skill's icon data lists Phosphor and Lucide as options; Lucide chosen because its stroke geometry is simple (`fill:none; stroke:currentColor; stroke-linecap:round; stroke-linejoin:round`) and inlines cleanly into a prototype with no build step.
- Sizes: 16px (inline in rows, buttons, nav), 20px (top bar, empty-state action buttons), 24px (rare), 40px (empty state). Always `width/height` explicit, `flex:none`.
- **Stroke: 1.5px at 16/20px (set `stroke-width="1.5"`, pairs with 13px Inter), 1.75 at 24px, 1.25 at 40px.** Stroke width must be identical across the app. `aria-hidden="true"` when beside text; icon-only needs `aria-label`. Color = `currentColor` (text-2 default, text-1 on hover/active). No emoji as icons.

Icons needed (~44), Lucide names:
Navigation/app: `layout-dashboard` (home), `list-checks` (tasks), `server` (machines), `settings`, `search`, `command`, `panel-left`, `bell`, `help-circle`, `log-out`, `plus`, `more-horizontal`, `chevron-right`, `chevron-down`, `arrow-up-right`, `x`, `check`.
Git/code: `git-pull-request`, `git-branch`, `git-commit-horizontal`, `git-merge`, `file-diff`, `file-text`, `folder-tree`, `terminal`, `code-2`, `github`, `copy`.
Status: `circle-dot` (needs you), `alert-triangle` (failed), `loader-2` (working, spin), `check-circle-2` (ready), `moon` (asleep), `circle-slash` (offline).
Agent/machine: `bot` (Concierge), `send` (composer), `paperclip`, `laptop`, `cpu`, `hard-drive`, `wifi`/`wifi-off`, `play`, `pause`, `rotate-cw` (retry), `trash-2`, `key-round` (token), `qr-code`/`link` (add-machine pairing), `clock`, `sun`/`moon-star` (theme; `moon` reserved for asleep, so use `moon-star` for theme).

---
## 7. Motion

Tokens: `--dur-instant:80ms` (hover color), `--dur-fast:120ms` (buttons, toggles, tabs), `--dur-base:180ms` (menus, popovers, toasts in), `--dur-slow:260ms` (modal, drawer, page panel), `--dur-exit` = 0.7 x enter. `--ease-out: cubic-bezier(.2,.7,.2,1)` (enter, default), `--ease-in: cubic-bezier(.4,0,1,1)` (exit), `--ease-inout: cubic-bezier(.4,0,.2,1)` (moves/resizes).
Rules:
1. Animate only `opacity` and `transform` (and color/background). Never width/height/top/left; use `grid-template-rows` 0fr to 1fr for accordions.
2. Motion must mean something: state change, spatial origin (popover scales from trigger, 0.97 to 1), or liveness (spinner, pulse). No decorative loops except status indicators in progress.
3. Hover feedback <=120ms; nothing in primary flows over 260ms; stagger list entrance <=20ms per item, max 8 items.
4. Streaming text appears without per-character animation; auto-scroll only if user is at bottom ("Jump to latest" pill otherwise).
5. Live-update rows: brief 600ms background flash (`--accent-bg` fading to transparent) when a status changes.
6. `@media (prefers-reduced-motion: reduce)`: durations to 0.01ms, remove translate/scale, spinners become static glyph + text "Working...", pulses/shimmer/caret blink off, progress indeterminate becomes striped static, smooth-scroll off. State must still be communicated by text/glyph.
7. Respect page visibility: pause infinite animations when tab hidden.

---
## 8. Accessibility checklist

- [ ] Text contrast >= 4.5:1 (all tokens above verified); UI components/glyphs/focus >= 3:1 (`--border-control`, status glyphs verified).
- [ ] No info by color alone: every status has glyph + label; diffs show +/-; charts use line styles + direct labels + table fallback.
- [ ] Visible `:focus-visible` ring on every interactive element, never `outline:none` without replacement; ring not clipped by overflow (use inset ring in lists/tables).
- [ ] Full keyboard operation; logical tab order; skip-to-content link; roving tabindex in tabs, segmented controls, lists; Esc closes overlays; shortcuts do not fire inside inputs, are listed in a help dialog, and are not single-key-only globally unless inactive in text fields (WCAG 2.1.4).
- [ ] Modal/palette: focus moves in, trapped, returns to opener; background `inert`; `aria-modal`.
- [ ] Semantics: landmarks (nav, main, header), one h1/page, lists as `ul/li` or `role=table/row` with proper headers, `aria-sort`, `aria-current="page"` in nav, `aria-selected` in tabs, `role=switch` with `aria-checked`.
- [ ] Live regions: toasts `role=status`, errors `role=alert`, chat stream `aria-live=polite` on the latest message only (not whole log), status changes announced ("Task 142 needs you").
- [ ] Touch targets >= 24x24 CSS px visually and >= 44x44 hit area on coarse pointers (padding, not size) with 8px gap.
- [ ] Labels: visible label for every field, errors adjacent + `aria-describedby` + `aria-invalid`, inputs have proper `type`/`autocomplete`, form values preserved after errors.
- [ ] Support 200% zoom and 320px width without horizontal page scroll (tables scroll in container); text resizes with rem; relative dates have `<time datetime>` and absolute value on hover/focus.
- [ ] `prefers-reduced-motion`, `prefers-color-scheme`, `forced-colors` (use `Canvas/CanvasText`, keep borders on pills and buttons) honored; `color-scheme: light dark` set so native controls match.
- [ ] Icon-only controls have `aria-label`; decorative icons `aria-hidden`; terminal/diff regions are focusable (`tabindex=0`, `role=region` + label) so keyboard users can scroll.
- [ ] Loading: `aria-busy`, no flash <200ms, layout reserved (CLS < 0.1).
- [ ] macOS worker app: honor system accent/reduced-motion/increase-contrast; menu-bar items have text labels; VoiceOver labels for status icon.

---
## 9. Where the skill was wrong or silent

Wrong / poor fit
- The `--design-system` generator is landing-page oriented (hero/CTA/FAQ patterns, decorative styles). Irrelevant for an app shell; ignored.
- Style DB's closest hit ("Data-Dense Dashboard") is BI-flavored: light-gray #F5F5F5 background, 8-12px padding, "export" checklist. Used only for density hints (36px rows, 12-14px type); its color advice (neutral + blue/green/red) was replaced by our status semantics.
- "Developer Tool / IDE" palette: slate #0F172A with green #22C55E accent ("run green"). Conflicts with a status system where green means "ready"; accent set to indigo instead. Its border #475569 and `On Destructive: #000` are also mediocre.
- Typography top hit "Terminal CLI Monospace" (all-mono, strict 12/14/16pt, weight 400 only, line-height 1.2x) is too aggressive for a chat-first product; chose Inter + JetBrains Mono.
- Generic UX rules: "Base 16px, line-height 1.5, 44px touch" are mobile/consumer defaults; dev tools use 13px/20px, 32px controls. Treated 44px as a coarse-pointer hit-area rule only. "Toast 3-5s" extended to 5-8s for errors with pause on hover.
- Several queries returned 0 or irrelevant matches ("agent ops console" style: 0 results; "command palette" UX returned generic keyboard-nav only; "dense data table" returned mobile overflow rule).

Not covered by the skill (decided here)
- Status vocabulary for agent/ops systems (needs-you/failed/working/ready/asleep/offline), glyph pairing, and pill tint contrast (light-mode status text on 10% tint failed 4.5 for 4 of 6 hues until darker `-text` variants were introduced).
- Diff viewer, terminal/log block, command palette, sidebar/top-bar specs, segmented control, live-update row patterns, meters.
- Input border contrast: a common token like #D4D4D8 fails WCAG 1.4.11 (2.56); separate `--border-control` required.
- Dark-mode surface elevation by lightness steps instead of shadows; text-3 on sunken fails in light (4.40).
- Time-series guidance exists (line chart, <=6 series, table fallback) but no dashboard sparkline/meter spec.
- Web-sourced values not verified against official token files (Vercel 4/6/8/12/16 radii and #171717/#FAFAFA from third-party extractions; Raycast 6px row radius from a clone; Linear 2026 refresh specifics unavailable beyond "smaller icons, muted inactive sidebar text, more vertical padding", which informed our 16px/1.5 stroke, text-2 inactive nav). Treat them as conventions, not citations.
