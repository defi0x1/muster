# Visual and interaction audit: Mesh clickable prototype (mac/index.html)

Method: all 31 SCREENS entries (indices 0-30) captured headless at 1600x900 light (`shots/L_*.png`; wizard states re-shot as `shots/W_1-6.png` after seeding app state). A 22-screen subset was captured at 1280x800 (`M_*`), 820x900 (`N_*`) and dark 1600x900 (`D_*`), plus modals (`modal_screens`, `modal_tour`, `modal_tour_n`, `modal_screens_d`), demo bar (`demobar`), and phone (`phone`). Source checked: proto2/base.css, extra.css, mac.css, proto3.js. Only this report was written.

Severity: P0 broken/illegible, P1 clearly un-production-like, P2 polish. Screen IDs are the SCREENS ids (S-xx / W-xx) plus the SCREENS index in brackets.

Note on shot state: `jump` to an index straight from boot leaves `S.stage="repo"`, so the wizard screens (idx 1-6) show the Connect-repo page in the website pane. That is itself a defect (X-1). Wizard findings below use the correctly seeded shots.

## Cross-cutting defects (apply to many screens, listed once, referenced as X-n)

| ID | Defect | Sev | Fix |
|---|---|---|---|
| X-1 | Screen map "Open" for S-02 wizard states (idx 1-6) and W-01 (idx 25) leaves the website pane on "Connect your repository" because `jump` does not set `S.stage="app"`; the state you asked to see is only half shown. | P0 | Make each SCREENS setter set a full state (stage, view, repoOn), not just the fields it cares about. |
| X-2 | No selected state for any `.chip` toggle: tabs (Conversation/Changes/Files/Details), segmented (Tasks/Git history/All files), settings tabs, machine tabs, OS picker. Markup sets `aria-pressed` but no CSS targets `[aria-pressed="true"]`. User cannot tell which tab they are on. | P0 | Add `.chip[aria-pressed=true]` (accent-soft bg, accent border/ink, weight 600) and convert to a real Tabs component with underline. |
| X-3 | At <=820px the sidebar nav is broken: the nav becomes a tall full-height column of pills ("Mach..." clipped, Settings unreachable, active pill is a 700px tall rectangle). `.side` is `flex-direction:row` but stretches to row height and `.shell` grid rows give it the content area. | P0 | In the container query set `.side{align-self:start;height:auto}` and `.shell{grid-template-rows:auto 1fr}`; use a bottom tab bar or a top scroller with fixed 44px height. |
| X-4 | Phone overlay appears automatically in states idx 10, 13, 19, 29, 30 and covers the Agent-logins card and worker content (clips the `npm install` command mid-token). Looks like a stray bug, not a device mock. | P1 | Do not auto-open. Show the phone as a docked, labelled "Phone preview" panel, not an overlay on content; add a visible device mock with notch-safe padding. |
| X-5 | "Demo controls" pill (fixed bottom centre) overlaps real content on every scrolling screen (e.g. "Asked you to approve the dependency" text collides with it). | P1 | Move to a corner dock outside the app frame or make it draggable and 100% opaque only on hover; never over content. |
| X-6 | Faux macOS chrome: the pane header title bar stays light in dark mode (hard-coded `#ececf0` gradient). Traffic lights are non-functional dots. Address-bar field has no icon/lock/back-forward; the URL text is centred monospace. Reads as a mockup, not a browser. | P1 | Theme the header with tokens; add lock icon, back/forward chevrons, reload; use system font for the title. |
| X-7 | Emoji/glyph-as-icon use: status uses unicode (`◆`, `✕`, `→`, `·`) and ad hoc inline SVG with inconsistent weights; the tray icon is a custom 3-node graph; a literal Apple glyph U+F8FF in the menu bar renders. No consistent icon set. | P1 | Adopt one icon set (Lucide/Phosphor 16 and 20px, 1.5px stroke) with a single `<Icon>` component. |
| X-8 | Everything is a bordered card with 1px grey stroke; cards inside cards (Wizard card > OS card > code block; Settings > card > pill). No elevation hierarchy, so nothing is primary. | P1 | Use 3 surface levels (page, card, inset), drop borders on nested items, one shadow token. |
| X-9 | Type hierarchy is flat: card headings 15px display font are nearly equal to 13-14px body; many 11-12px mono labels (`.eyebrow`, tiles, diagram text 9-10px). Mono used for decoration (pills, step labels, tile captions), hurting legibility. Diagram SVG text becomes ~7px at 1280. | P1 | Define a scale (12/14/16/20/28), reserve mono for code and ids, min 12px everywhere including SVG diagrams. |
| X-10 | Missing interaction states: no `:active`, no loading/skeleton, no disabled styling beyond opacity, no spinner on async-looking actions ("Authorize", "Send", "Merge"), no error state on forms, no inline validation. Only `.btn:hover` (border colour) exists. Focus ring exists but is the only affordance on `.chip`/`.side` buttons. | P1 | Add pressed/hover/loading/disabled variants to Button; add toast/inline error pattern; add skeletons for lists. |
| X-11 | Tap targets: `.btn.sm` is 3px 9px padding (about 26px tall), `.chip` 3px 11px (about 26px), checkboxes unstyled 13px, diff line-number buttons about 18px. | P1 | 36px min on desktop, 44px on touch; use hit-slop. |
| X-12 | Buttons are dull: `.btn` is a white pill with a 1px border; destructive is red outline only (no hierarchy between Deny, Stop, Remove). Approve green solid next to Deny outline is fine, but the same "bad" outline is used for destructive irreversible actions (Remove machine) and low-risk ones (No, cancel). | P2 | Button variants: primary, secondary, ghost, destructive-solid, destructive-subtle, with size scale. |
| X-13 | Vast dead space. Content is left-anchored in a max-wide pane with no max-width/centring; lower 40-60% of most screens is blank (Landing, Repo, Wizard, Remote, Settings, Task details). | P1 | Constrain content to a 720-960px column, vertically place primary action sensibly, add right rail where useful. |
| X-14 | Copy is developer-ish inside UI: "Simulate: run it on the computer", "Prototype - example data", "(name not final)" repeated in the chat header and inside system messages, "Later: web IDE, shared chats, teams" in the nav. Demo scaffolding is mixed into product surfaces. | P1 | Move all simulate controls to a demo drawer; strip "(name not final)" from real surfaces. |
| X-15 | Dark mode: broad coverage is good, but pane-header chrome stays light, the asleep card (`#0E151B`) vanishes into the dark surface, phone bezel becomes white (`--ink`), diff additions are low contrast, primary button text relies on `--accent-ink` flip (fine), and terminal blocks lose their separation. | P1 | Per-theme tokens for chrome, terminal, and sleep card; add elevation by lightness not border. |

## Per-screen tables

### S-01 Landing and sign-up [0]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-01a | Pure text landing: no logo/wordmark (only "AGENT RUNNER MESH" in 11px mono), no product visual; the top 45% holds three plain cards then 55% blank. Reads as a wireframe. | P1 | Add real brand header, hero illustration/screenshot, trust row; centre the column. |
| S-01b | H1 capped at `20ch`, left aligned, leaves the right half empty at 1600px. | P2 | Two-column hero (copy left, product image right). |
| S-01c | "Sign up with a passkey" and "Sign in" have same height but no icon; passkey has no explanation or key icon; no footer, no legal, no pricing. | P2 | Add passkey icon, helper text, footer. |
| S-01d | Three feature cards have no icons and uneven text; middle card wraps to two lines, third one line. | P2 | Icons plus equal copy length. |

### S-02 Add a machine: waiting [1] (W_1)
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-02a | Stepper "1 Run the command ... 4 Done" is mono-font pills; completed steps in green outline look identical to links; no connectors, no check icons. | P1 | Real stepper with numbered circles, connectors, checkmarks. |
| S-02b | OS picker `Mac / Windows / Linux` has no selected state (X-2) despite "We think this is a Windows PC". | P0 | Selected style, add OS icons. |
| S-02c | Nested boxes: card > grey "How should Windows run agents?" panel > radio rows; the radios are native 13px controls. | P1 | Radio cards (whole row selectable, 44px). |
| S-02d | Command block has no Copy button; the command contains a comment (`# needs administrator ...`) that will break when pasted. Primary CTA is "Simulate: ..." (demo scaffolding as primary). | P1 | Copy button with copied feedback; real CTA "I've run it"; demo actions go to a demo drawer. |
| S-02e | Four buttons in one row (primary + 2 simulates + Cancel) with equal weight. | P2 | One primary, others ghost. |
| S-02f | Bottom info note "The right-hand side shows..." is prototype narration. | P2 | Remove from product surface. |
| S-02g | Right pane (the "other computer") is a single dark strip then 90% empty white window. | P2 | Fill with a faithful terminal window mock that fills height. |

### S-02 Confirm the code [2]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-02h | The security-critical code `K7QX-MH2P` is body-weight inline text in a sentence; for a verify-both-sides step it should be the hero. | P1 | Large monospace code block with grouping, copy, and a timer. |
| S-02i | "Yes, same code" primary and "No, cancel" red outline have near-equal prominence; risky mismatch path has no warning icon. | P2 | Make "No" a clear destructive-secondary with warning text. |
| S-02j | Right pane warning bar is sand yellow with black text on a dark console above; two disconnected styles. | P2 | Unify notice component. |

### S-02 Setup check [3] (W_3)
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-02k | Identical to "Confirm the code" in the screenshot; the transient check ticks are not captured, so the state is not demonstrable in the Screen map. | P1 | Freeze the state with ticks mid-progress (git ok, Claude signed in, Codex, sandbox running) and a progress indicator. |
| S-02l | No loading indicator or per-check spinner anywhere on the checks step. | P1 | Checklist with spinner/check icons. |

### S-02 Paired and trusted [4]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-02m | Success state has no success visual (no check icon/confetti/colour); heading plain. Key-value table is label/value with no icon. | P1 | Success header with check, summary list. |
| S-02n | "Keep this computer available after a restart?" uses two chips ("Yes", "Only when I run it") with no selected state, then Continue; ambiguous whether a choice was made. | P0 | Radio cards with selected state; disable Continue until chosen. |
| S-02o | Right pane log is a 9-line unwrapped wall of mono text (wraps mid-sentence: "sandbox / ready"). | P2 | Structured log lines with ok icons. |

### S-02 Blocked by a firewall [5]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-02p | Error card has no error colour/icon; same neutral white as success (only the title says it). "Fix:" is bold inline text. | P1 | Danger-accent notice with icon, "Fix" as a numbered step list. |
| S-02q | Stepper still shows "1 Run the command" with no failed marker. | P2 | Show failed step in red with an x. |
| S-02r | "Copy details for IT" gives no copied feedback visible; no link to docs. | P2 | Toast plus "View network requirements" link. |

### S-02 Code expired [6]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-02s | Same neutral card as success; no clock/expired icon; no countdown history. Short empty card then dead space. | P2 | Expired icon, show old code struck through, auto-regenerate option. |

### S-03 Connect your repository [7]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-03a | Repo picker radios are native and the first is pre-checked but greyed (looks disabled); list rows are mono text with no repo avatar, privacy badge or last-updated. | P1 | Selectable list with avatar, visibility badge, last push, clear selected style. |
| S-03b | Permission list uses `+` and `-` characters as icons, same size and colour as body; the one limitation line uses "−" which reads as a minus. | P1 | Check/lock/x icons, group "Can" vs "Cannot". |
| S-03c | The "GitHub - Authorize Agent Runner Mesh" panel is a grey card pretending to be GitHub's page with no GitHub logo; reads as fake. | P2 | Use a recognisable mock consent screen with logo or avoid mimicry. |
| S-03d | Card is 560px at left of a 960px pane, the right 40% empty; Stepper (`1 Account` `2 First machine` `3 Repository`) is mono pills all green-outline. | P2 | Centre column, real stepper. |

### S-04 Home: first time, no machine [8]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-04a | Does not show an empty state: it shows a populated chat/live view with macbook-air online, because step jump leaves earlier state. The promised "one action" empty state is never shown. | P0 | Build the actual empty state: illustration, one "Add your first machine" CTA; setter must reset machines. |
| S-04b | The repo banner "No repository connected" has a primary Connect GitHub button AND the home shows a "Nothing needs you." strip - two competing top bars. | P1 | Single status header. |

### S-04 Home: nothing needs you [9]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-04c | Triple header stack: repobar (breadcrumb text + "acce..." truncated) + "Nothing needs you." strip + "Chat with the Concierge, the communicator agent (name not final)" which wraps to two lines. | P1 | One compact header; remove "(name not final)"; truncate repobar with a tooltip, not "acce...". |
| S-04d | Live side panel is a wall of 15 stacked elements (8 number tiles, SVG graph with ~8px labels, legend paragraph, "Agents talking...", "Git, as the agents see it", machines). Heavy density, 12 mono eyebrow labels; chat itself gets the left 40%. | P1 | Tab or collapse the Live panel; default to chat-first with a slim status rail. |
| S-04e | Tiles "0 Need you / 0 Working..." with 11px labels that wrap ("Need you" breaks to two lines at 820 and 1280). | P2 | Equal-width tiles with 1-line labels or icons. |
| S-04f | Chat bubbles use dark-blue-on-grey agent card with blue "Concierge" label but no avatar; timestamps absent; the composer has suggestion chips above an input that looks the same as chips. | P1 | Avatars, timestamps, grouped messages, composer with attach/send icon. |
| S-04g | Concierge system "mono" line (centered, 11px) wraps awkwardly ("Tools: list machines, start a task, read status."). | P2 | Use a proper system-message style. |
| S-04h | Chat scroll region is clipped mid-card under the header at 1280 and with the approvals strip (see M_10): a card is cut at the top edge with no fade or scroll cue. | P1 | Scroll shadow or start the list at a clean boundary. |

### S-04 Home: something needs you [10]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-04i | Approval row is the right idea (Approve/Deny inline, command in code) but "Needs you" label is amber diamond glyph; Approve green and Deny outline are small (26px). | P1 | 36px buttons, shield icon, risk level tag. |
| S-04j | Home nav badge `1` is fine but the page also has `1 needs you` text; good. The needs panel pushes the chat down and shrinks it to ~300px tall at 900px. | P1 | Make approvals a docked banner with max-height and collapse. |
| S-04k | Phone overlay appears over worker panel (X-4); Demo controls pill overlaps text. | P1 | See X-4, X-5. |

### S-05 Tasks [11]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-05a | Segmented "Tasks / Git history / All files" has no selected state (X-2). | P0 | See X-2. |
| S-05b | Task cards: title, status right, meta, progress bar, last line. Every card has a full-width progress bar, even Done tasks (full blue, same as working). Progress bar blue for done vs green should differ. | P1 | Hide bar on done, colour by state. |
| S-05c | Meta line "on macbook-air - $0.06 - 11k tokens - 6 min" uses middle dots in 13px muted; dense. | P2 | Chips with icons. |
| S-05d | "Decisions so far" card is a bullet list with default bullet; unrelated to tasks list hierarchy. | P2 | Timeline/decision log component. |
| S-05e | No filter/search/sort, no empty/loading state; cards not obviously clickable (no chevron/hover). | P1 | Add row hover, chevron, filter bar. |

### S-06 Task: conversation [12]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-06a | Tab selected state missing (X-2); stacked above are "All tasks" back button, title, goal card, tab row, then controls row (Pause / Stop / input / Send): 5 horizontal bands before any content. | P0/P1 | Sticky compact header; merge controls into composer. |
| S-06b | "Conversation" tab shows "What the agent did" / "Questions it asked" cards - it is a log, not a conversation; no chat bubbles. Timeline times in 11px mono, chips for tool calls with unwrapped mono text. | P1 | Real thread with avatars and collapsible tool-call rows. |
| S-06c | Pause (neutral) and Stop (red outline) adjacent with the same size; Stop is destructive and has no confirm. | P1 | Confirm dialog, separate Stop visually. |
| S-06d | "Working" spinner glyph is a half-circle `C` in 12px, not animated in screenshot, low visibility. | P2 | Proper spinner. |
| S-06e | "GOAL (FIXED)" eyebrow is mono caps; goal card is grey on white with extra paragraph; reads like a code comment. | P2 | Task summary header with owner, machine badge. |

### S-06 Task: changes [13]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-06f | Good: real diff with +/- tint and line numbers. But the diff has no syntax highlighting, no file tree, and the two files' headers are not visually separate (`tests/export/invoice.test.ts` header bleeds into previous block). | P1 | Per-file collapsible cards, syntax colours, +N -M counts. |
| S-06g | PR card shows a status "Ready to review" in amber diamond AND the header already says "Ready to review" in green check: two different icons/colours for the same state. | P1 | One status component. |
| S-06h | "Merge pull request #128" is a solid green full-weight button next to "Open on GitHub"; there is no merge confirmation, no checks list (tests passed (24) is plain text). | P1 | CI checks list, merge confirmation, method select. |
| S-06i | Diff line-number buttons (18px targets) with no hover affordance other than colour. | P2 | Show a "+" comment button on row hover. |
| S-06j | Phone overlay covers content. | P1 | X-4. |

### S-06 Task: files [14]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-06k | File list is plain mono text with right-aligned sizes; no file icons, no download/preview buttons, no thumbnails despite "previews". The "(9 files)" row hides content. | P1 | Rows with type icon, thumbnail preview, download, expand group. |
| S-06l | Below the list 60% empty. | P2 | Content fits; add storage usage card. |

### S-06 Task: details [15]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-06m | Key-value table in mono (`src/export/** tests/export/**` wraps mid-token) with 7 rows at 13px; wraps "150k tokens - 20 min - 2 review rounds" onto 2 lines. | P2 | Proper definition list with chips for paths. |
| S-06n | Right card "Check before it can say done: Not run yet" is mostly empty (one line) beside a tall left card; unbalanced two-column. | P2 | Single column or equal content. |
| S-06o | Activity details row: tiny "kept" pill with inconsistent vertical alignment against the text. | P2 | Align baseline. |

### S-06 Task: failed [16]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-06p | Failure is only a small red "Failed" label top right. No failure banner, no reason, no logs, no Retry/Restart/Open on machine action; body is the same conversation as working. The error state is not designed. | P0 | Error banner with cause, last log lines, Retry/Reassign. |
| S-06q | Pause/Stop controls vanish with no explanation; Home badge still shows `1`. | P1 | Replace with Retry; clear badge. |

### S-07 All files [17]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-07a | Two explanatory cards ("Storage", "Git and large files stay apart") precede the table; message repeats the intro text above. | P2 | One summary strip. |
| S-07b | Table with FILE/SIZE/FINGERPRINT in mono uppercase headings; fingerprints are raw hex; no sort, no row actions, no checkbox. | P1 | Real data-table with sort, copy hash on hover, download. |
| S-07c | No tab selection (X-2). | P0 | X-2. |

### S-08 Machines [18]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-08a | Cards are solid: heading, state, badges, bars, buttons. But three badge styles on one row (green Sandboxed text, outlined mono "Chat runs here", grey "Busy 0 of 2"). | P1 | One Badge component with semantic variants. |
| S-08b | "Simulate: close the lid" button sits next to "Open" at equal weight on production-looking cards. | P1 | Move to demo drawer (X-14). |
| S-08c | CPU/Memory mini bars at 11px with 54px label column; both machines' bars look equal blue at 9% vs 43% (no colour threshold). | P2 | Colour by load, add tooltip. |
| S-08d | "Last 24 hours" timeline: pale blue/dark blue/green bars with no legend (which colour is what), no tooltips, time labels offset from gridlines, odd empty left 35%. | P1 | Legend, tooltips, consistent colours, label alignment. |
| S-08e | Card heights are unequal (macbook card shorter than office card; whitespace under buttons). | P2 | Grid with equal row height. |

### S-08 Machines: one asleep [19]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-08f | Asleep state is a black rounded square dropped in the card's top right corner next to the machine name (looks like a broken image), with "Asleep" 11px text. Card still shows full CPU/Memory 0% bars. | P1 | Neutral badge and dimmed card, hide meters. |
| S-08g | Dashed "asleep" segment in the timeline is nearly invisible (dashed outline over green bar). | P2 | Hatched bar fill + legend. |
| S-08h | Phone overlay again (X-4). | P1 | X-4. |

### S-09 Machine: overview [20]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-09a | Tabs lack selected state (Overview not highlighted) (X-2). | P0 | X-2. |
| S-09b | Back navigation is a "All machines" button above title rather than breadcrumb; the Working indicator floats at far right with no relation to header. | P2 | Breadcrumb + header with actions menu. |
| S-09c | Two cards (Status / Agent logins) with unequal heights and a large empty space bottom-right; "expires in 21 days" is text with no warning styling near expiry. | P2 | Equal height, expiry warning chip. |

### S-09 Machine: remote access [21]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-09d | Whole screen is one sand-coloured warning box with a primary blue button; the sand notice + blue CTA is jarring, and the page is otherwise blank 70%. A security-sensitive feature has no off/on toggle visual, no list of who/when, no terminal preview. | P1 | Toggle row with status, last session, explanation; destructive-style confirm. |
| S-09e | Warning text block is long (3 lines at 14px) with no hierarchy between risk and benefit. | P2 | Bullets: what it does / risks / how it is logged. |

### S-09 Machine: activity [22]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-09f | **Overlap**: the amber "passes through" pill overlaps the description text ("answer passed to office-pc" renders over the pill; three rows). The pill's grid column is narrower than the pill. Reproduces at 1600, 1280, 820. | P0 | Give the badge column `min-content`/fixed width and align text to the next column. |
| S-09g | "the website -> office-pc" in mono wraps onto 2 lines in every row, doubling row height; 7 rows of mono 12px text is hard to scan. | P1 | Direction icon + short labels; fixed-width columns; filter chips. |
| S-09h | No filter, search, or time range; no empty state. | P2 | Add filters. |

### S-10 Settings [23]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-10a | Settings tab strip (Account/Repository/Chat/Privacy/Notifications/Security/Advanced) with no selected state (X-2); idx 23 opens "Privacy" content but no tab shows it (user cannot tell where they are). | P0 | X-2; use a left subnav for settings. |
| S-10b | Only one card on the page, rest blank (80% empty). No form controls, no toggles; the "Stays on your machines" green mono pill is the only visual. | P1 | Real settings rows with toggles and descriptions; retention table. |
| S-10c | Page title "Settings" uses the same size as in-page card titles. | P2 | Type scale. |

### S-11 Settings: advanced [24]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-11a | Explanatory banner "Advanced is for debugging..." is a grey note box; followed by "Show both sides" (demo toggle in product settings) with two unlabelled chip buttons (no selected state). | P1 | Remove demo toggle from product; segmented control with state. |
| S-11b | "How it connects" diagram: labels 11px/9px, lines in near-invisible grey, dashed lines crossing the centre node; "Your phone" and "Your browser" connect with identical line style. Legend is a long paragraph below. | P1 | Redraw with clear routes, legend chips, 12px min text. |
| S-11c | Activity details toolbar chips ("Everything", "What this website keeps") overlap the heading at right and the long intro line is clipped by the Demo controls pill. | P2 | Wrap toolbar; fix overlap. |

### W-01 Install terminal [25] (machine app pane)
| ID | Defect | Sev | Fix |
|---|---|---|---|
| W-01a | Website pane shows Connect-repo (X-1); worker pane is a 9-line terminal strip. "Another computer - office-pc" title with "POWERSHELL ON YOUR PC" eyebrow in mono; terminal has no PowerShell chrome (blue titlebar/prompt `PS C:\>`). | P1 | Faithful terminal chrome per OS; fill window. |

### W-02 Status [26]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| W-02a | Desktop app is five stacked white cards in a browser-like window; looks like a web page, not a menu-bar/tray app. No native-feel header, no tray popover, no status hero. | P1 | Tray popover and window with a large status header ("Connected, ready"). |
| W-02b | Window title "Mesh Worker - macbook-air" then in-body "macbook-air" again plus `macOS 15` mono pill: duplicate. | P2 | Remove duplicate. |
| W-02c | Tabs `Status / Settings / Command line` have no selected state (X-2); on this screen none look active. | P0 | X-2. |
| W-02d | Load bars in blue with tiny 9%/26% labels; card "Tasks on this machine" shows "Done" for tasks that are history. | P2 | Show running only; history link. |

### W-03 Settings [27]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| W-03a | Checkboxes are native, unstyled 13px (X-11); rows with tiny help text under. "Allow remote access" unchecked with red caution text absent. | P1 | Switch component with 44px row. |
| W-03b | "Remove this machine" red outline sits directly under Updates with no spacing/separation or danger zone grouping. | P1 | Danger zone card, confirm dialog (exists) styled consistently. |

### W-04 Command line [28]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| W-04a | Terminal block is good looking (dark, mono) but it is the only dark element in a white window; log lines wrap mid-sentence ("Skips the website." on its own line). No copy, no scroll bar, no command input. | P2 | Fixed-width log, copy button, working prompt. |

### S-12 Git history [29]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| S-12a | Good concept; but graph labels are ~9-10px, branch labels overlap each other ("Format dates in UTC" / "Add regression test" / branch caption stacked at nearly identical y with no leader lines); the second branch ("Add preview script") floats with no connecting line to main. | P0/P1 | Redraw with 12px labels, consistent lanes, leader lines, and a hover card. |
| S-12b | At 820px the graph is clipped at the right edge by overflow-x with no scroll cue; "Merge #128" disappears. | P1 | Make the graph scale or show an overflow shadow/scrollbar. |
| S-12c | Segmented tab selection missing (X-2). Task branches table: row text wraps ("macbook-air" splits at the hyphen: "macbook- / air"); empty STATE column header at 820. | P1 | Fixed column widths; badge for PR state. |
| S-12d | Branch/Merge states shown in sentence form ("pull request #128 merged") instead of badges. | P2 | State badges. |

### W-05 Asleep [30]
| ID | Defect | Sev | Fix |
|---|---|---|---|
| W-05a | Sleeping app is a black card with grey text and a text button "Simulate: open the lid". In dark mode the card disappears into the surface (D_30). Moon icon is a 7px glyph. | P1 | Dimmed app with moon icon 32px, and neutral card. |
| W-05b | Home (website pane) in the asleep state: chat is replaced by a small black "Runs on macbook-air - asleep" square plus a warning card. Good concept (explains consequences) but the black chip next to the text and the stacked warning feels cluttered. | P1 | Inline status banner with 2 actions; keep chat history readable. |

### Modals and overlays
| ID | Defect | Sev | Fix |
|---|---|---|---|
| M-1 Screen map | Good content, but the modal is 760px with ~30 rows of same-weight text, no search, no group collapse, the underlying page is only 50% dimmed so the product behind stays distracting; "Open" buttons identical on every row; dark-mode OK. IDs `S-02` repeated for 6 rows. | P2 | Group by flow with collapse, search, thumbnail; scrim 60%. |
| M-2 What it can do | Clean list; no icons; "Show me" buttons are secondary; bottom entries cut off with no scroll shadow. | P2 | Icons, scroll fade. |
| M-3 Confirm/remove dialogs | Modal styling is the same plain card; no focus trap evident, no Escape hint, destructive action is red outline, not solid. | P1 | Dialog with icon, solid destructive primary, focus management. |
| M-4 Phone overlay | See X-4; bezel is a thick `--ink` border (white in dark mode); content is a clipped card (command truncated mid-token with no ellipsis); status bar "9:41" only. No dynamic island/home indicator. | P1 | Proper device frame, truncated code with ellipsis/scroll hint. |
| M-5 Demo bar | Blue-tinted bar "Demo 10 of 13 / Working / Next: ..." plus a second bar of chips: two bars of chrome above the "app" (about 90px). | P2 | Collapse to one thin bar. |
| M-6 Toast | Dark pill, fine; no icon, no dismiss/action. | P2 | Add icon, action. |
| M-7 Narrow modal (820) | Modals use fixed `max-height:90%` and full-bleed width; the bottom rows are hidden without scroll cue (modal_tour_n). | P2 | Sheet layout on narrow widths. |

## Responsive summary
| Width | Result |
|---|---|
| 1600x900 | Best case. Two windows side by side. Large empty areas on simple screens. |
| 1280x800 | Layout holds; Live panel flips beside chat and squeezes chat to about 360px; tile labels wrap; SVG labels become unreadable; chat top is clipped under the sticky header (M_10). |
| 820x900 | Broken: sidebar nav collapse bug (X-3), website and worker windows stack with page scrolling, repobar wraps onto 2 rows with "acce..." truncation, git graph clipped, tile grid cramped, phone overlay covers 25% of the viewport. |

## What is visually good and should stay
- Calm, coherent palette: cool blue-grey surfaces, one accent, semantic green/amber/red with soft backgrounds; dark mode tokens are well chosen and cover most surfaces.
- Display font (Bricolage Grotesque) for headings gives personality; IBM Plex body and mono pair well.
- Status vocabulary (Working / Done / Needs you / Failed / Asleep) with consistent icon-plus-text shape; asleep is correctly neutral rather than alarming.
- Approval row on Home: inline command preview with Approve/Deny; badge on nav item; the pattern is right.
- Diff view with add/remove tint and line numbers; PR card with a clear Merge action.
- Plain-language copy and explanations of trust and data location (strong trust messaging); machine cards that surface state, protection, and heartbeat.
- The macOS desktop wrapper (menu bar tray icon with status dot) sells the two-sided concept well.
- Machine timeline and the "How it connects" diagram are valuable ideas, just under-drawn.
- Skip-able demo controls (Hide demo controls) and the Screen map are excellent for review.

## Top 15 systemic issues (ranked by how much they make it feel "not production")
1. No selected/active state on any tab, segmented control, chip toggle or radio-chip (aria-pressed set but unstyled); users cannot tell where they are (X-2).
2. Everything is a bordered white card on a white pane: no elevation or surface hierarchy, cards in cards; wireframe look (X-8).
3. Flat type hierarchy and over-use of 9-12px monospace for labels, tiles, diagrams and pills; diagram text illegible at 1280 (X-9).
4. Prototype scaffolding in product surfaces: "Simulate: ..." as primary buttons, "(name not final)", "Later: web IDE...", narration notes, the "Show both sides" setting (X-14).
5. Missing interaction states everywhere: no active, loading, skeleton, error, success feedback (copied, merged, approved), only a border-colour hover (X-10).
6. Layout breakage at narrow widths, especially the sidebar nav turning into a tall clipped column (X-3) and clipped graphs/tables.
7. Overlap and truncation bugs: "passes through" pill over text (S-09f), "acce..." in the repobar, "macbook- / air" wrap, command cut mid-token in phone, Demo controls pill covering content (X-5).
8. Large dead space and left-anchored content with no max-width or composition; screens look unfinished (X-13).
9. Failure and empty states are undesigned: Failed task shows only a label (S-06p), "no machine" home is not an empty state (S-04a), no loading skeletons.
10. Fake browser/macOS chrome that is light in dark mode, with inert traffic lights and no browser controls (X-6, X-15).
11. Icon system is ad hoc: unicode glyphs (`+ - ◆ ✕`), a few inline SVGs, no set; status colours without consistent shapes (X-7).
12. Information density on Home: 15 stacked elements in the Live pane, triple header stack, competing banners; no progressive disclosure (S-04c, S-04d).
13. Small hit targets (26px buttons/chips, 13px native checkboxes/radios, 18px diff gutters) (X-11).
14. Button hierarchy is weak: white outline default, red outline for all destructive actions, 3-4 equal-weight buttons in a row (X-12).
15. Wizard and demo-state fidelity: Screen map jumps leave wrong state (X-1), setup-checks state is not shown (S-02k), automatic phone overlay (X-4) - the review tool itself looks buggy.

## Proposed reusable components (fix most issues)
1. `Tabs` / `SegmentedControl` (underline or pill, selected, focus, keyboard arrows, 36-44px height) - fixes issues 1, 6, 13.
2. `Button` (primary / secondary / ghost / destructive-solid / destructive-subtle; sm/md/lg; hover, active, loading spinner, disabled) and `IconButton` - issues 5, 13, 14.
3. `Card` with three surface levels (page, raised, inset) and one shadow token, plus `Section` with title/description/action slot - issues 2, 8.
4. `StatusBadge` (icon + text + semantic color: working, needs-you, ready, done, failed, asleep, offline) used in task cards, machine cards, headers, and PR - issues 7, 11.
5. `Icon` wrapper over a single icon set; replaces glyphs and emoji - issue 11.
6. `Stepper` (numbered circles, connectors, done/active/failed) and `ChecklistProgress` (spinner/check rows) for the wizard - issue 15 and S-02.
7. `CodeBlock` with copy button, copied toast, horizontal scroll, optional prompt and "key code" large variant - S-02d, S-02h.
8. `Notice` / `Banner` (info, warn, danger, success with icon and action) replacing sand boxes, notes, repobar warnings - S-02p, S-09d.
9. `DataTable` (sticky header, sort, row hover, fixed column widths, row actions, overflow handling) for files, branches, activity - S-07b, S-09f, S-12c.
10. `Toggle` / `Switch` and `RadioCard` (whole-row hit target) for settings and wizard choices - issue 13, W-03a, S-02c.
11. `KeyValueList` (definition list with responsive wrap and chips for paths) - S-06m, S-09c.
12. `EmptyState` / `ErrorState` / `Skeleton` with illustration slot and primary action - issue 9.
13. `Dialog` and `Sheet` with focus trap, Escape, solid destructive primary, responsive bottom-sheet at narrow widths - M-3, M-7.
14. `AppShell` (sidebar to top-bar/bottom-tab at narrow width, fixed header, content max-width container, scroll shadows) - issues 3, 6, 8.
15. `ChatMessage` / `Composer` / `ToolCallRow` with avatars, timestamps, collapsible tool calls, suggestion chips as a distinct style - S-04f, S-06b.
16. `Chart` kit for Timeline, Git graph and Connection diagram (min 12px text, legend, tooltip, leader lines, scalable viewBox) - S-08d, S-11b, S-12a.
17. `DemoDrawer` (single collapsible dock, outside the app frame) that holds Simulate actions, step controls, phone preview, and screen map - issues 4, 15, X-4, X-5, X-14.
18. `WindowChrome` themed with tokens (light/dark), with real browser controls or a simple neutral frame - X-6, X-15.
