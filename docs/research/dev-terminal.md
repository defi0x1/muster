# Dev-terminal UI research for the Concierge app

Confidence tags: [F] fetched from the URL, [S] search snippet, [B] background knowledge, not verified in this session.
Many WebFetch targets returned thin or 404 results (docs pages that do not describe visuals). Anything not stated in a fetched source is tagged [B]. Contrast numbers in section 3 were computed (WCAG 2.x relative luminance), not copied.

---

## 1. Per-product findings

### Warp
- Source: https://www.warp.dev/terminal [F, thin]. The page confirms vertical tabs, and each tab carries metadata (git branch, worktrees, PRs). It also confirms an in-app code review of agent-made changes (comment, then send back to the agent), and customisable theme, input area and tab colours.
- [B] Signature motif: "blocks". Each command and its output form one card with a hairline divider. The block is selectable, and failure is shown by a red-tinted left edge or background. The input is a modern editor pinned at the bottom (multi-line, with a cursor), not a raw prompt line. Command palette on Cmd+P.
- Takeaway for us: a chat turn = a block. Prompt bar docked at the bottom. Status is a tint on a left rule, not a loud badge. Vertical tabs carry branch/PR metadata, which maps directly to "task rows with repo, branch, PR".

### Ghostty
- Source: https://ghostty.org/docs/config/reference [F, partial]. Cursor styles `block|bar|underline|block_hollow`. Cursor blinks by default. Unfocused splits are "slightly faded" (`unfocused-split-opacity`, min 0.15, 1 disables). `minimum-contrast` accepts 1 to 21. Emoji falls back to Apple Color Emoji.
- [B] Minimalist chrome, native tabs, default font JetBrains Mono, themes are plain 16-colour palettes plus bg/fg/cursor/selection.
- Takeaway: dim the unfocused pane instead of drawing heavier borders on the focused one. The hollow block cursor is the "unfocused input" state.

### Zed
- Source: https://raw.githubusercontent.com/zed-industries/zed/main/assets/themes/one/one.json [F]. One Dark: editor.background `#282c33`, surface `#2f343e`, title/status bar `#3b414d`, border `#464b57`, border.variant `#363c46`, text `#dce0e5`, text.muted `#a9afbc`, accent `#74ade8`, element.selected `#454a56`.
- Terminal ANSI: red `#e06c75`, green `#98c379`, yellow `#e5c07b`, blue `#61afef`, magenta `#c678dd`, cyan `#56b6c2`, bright_black `#636d83`. Syntax comment `#5d636f` (only 2.3:1 on the editor bg, so too low for text we need people to read).
- [B] Structure: a layered surface scale with hairline borders and no shadows. A status bar holds small low-contrast items. Cmd+Shift+P command palette and Cmd+P file finder, both centred with a ~1px border and a selected row filled with the element.selected colour. Collaboration cursors are coloured per player.
- Takeaway: three surface steps (editor / panel / bar) with 1px borders is the whole depth system. Per-agent or per-machine colour can reuse the "players" idea.

### Tabby
- Source: https://raw.githubusercontent.com/Eugeny/tabby/master/README.md [F]. Tabs can sit on any side. Nested split panes. Quake-mode dockable window. Multi-chord shortcuts. Profiles and an SSH connection manager. Community themes (Hype, Gruvbox, Catppuccin). Completion notifications ("process finished").
- Takeaway: the "process completed" notification is the same job as our "PR ready" toast. Profiles map to "machines".

### WezTerm
- Source: https://wezfurlong.org/wezterm/config/appearance.html [F, content not returned usably in the fetch summary; nothing extracted].
- [B] Retro tab bar (flat text tabs) vs fancy (rounded). `format-tab-title` lets you inject glyphs and numbers like `1: zsh`. `inactive_pane_hsb` dims unfocused panes by saturation and brightness. A command palette is available (Ctrl+Shift+P). Lua-scriptable status area on the right (workspace, time, battery).
- Takeaway: a tab title formatted as `index: name` plus a status area in the right of the top bar.

### Kitty
- Source: https://sw.kovidgoyal.net/kitty/conf/ [F, partial]. Cursor `#cccccc`, cursor text `#111111`, shape `block`.
- [B] Tab bar styles `fade` (default), `powerline`, `separator`, `slant`, `hidden`. Powerline tabs use `` / `` separators. `inactive_text_alpha` dims inactive windows. Visual bell is a brief flash on the window.
- Takeaway: for the web we should skip powerline glyphs (they require patched fonts) and use CSS-drawn separators.

### lazygit
- Source: https://raw.githubusercontent.com/jesseduffield/lazygit/master/docs/Config.md [F]. Defaults: `activeBorderColor` green bold, `inactiveBorderColor` default (the terminal fg), `searchingActiveBorderColor` cyan bold, `optionsTextColor` blue (the keybinding line), `selectedLineBgColor` blue on dark terminals, `unstagedChangesColor` red, `cherryPickedCommit` blue/cyan, `markedBaseCommit` blue/yellow. `gui.border` default `rounded` (others `single`, `double`, `hidden`, `bold`). Nerd-font icons off by default. `showCommandLog: true` with `commandLogSize: 8`. `showBottomLine: true`: a bottom line showing key hints, replaced by a loader during an in-progress action.
- [B] Layout: numbered panels on the left, stacked (1 Status, 2 Files, 3 Branches, 4 Commits, 5 Stash), a large main panel on the right showing the diff or log of the selected row, and a command log at the bottom right. Panel titles are embedded in the top border (`╭─ Files ─╮`) with a tab-like index number. `?` opens a per-context keybinding menu.
- Takeaway: green bold border = focus, "1 2 3 4 5" numbering for jump, bottom line with context-sensitive keys, a command log that shows exactly what the tool ran. A command log is directly valuable for us (shows what the agent ran on the machine).

### lazydocker
- Source: https://raw.githubusercontent.com/jesseduffield/lazydocker/master/README.md [F, thin]. Built with gocui. "Every common command one keypress away." Container/service state at a glance, logs (default last hour), ASCII graphs of metrics, attach, restart, remove, rebuild, prune. Project panel top-left.
- [B] Container state colours: running green, exited red/grey, health shown as `(healthy)`. Right-side tabs for Logs, Stats, Config, Env, Top. Stats are drawn as ASCII line graphs.
- Takeaway: state dot + name + short state text per row. Metrics as ASCII graph (we can use sparkline blocks).

### k9s
- Source: https://raw.githubusercontent.com/derailed/k9s/master/skins/stock.yaml [F]. Named colours only. body fg dodgerblue, bg black, logo orange. frame.border fg dodgerblue, focus aqua. menu fg white (dim), key dodgerblue, numKey fuchsia. crumbs fg black on steelblue, active orange. table fg blue, cursor black on aqua, mark darkgoldenrod, header white with sorter orange. status: new lightskyblue, modify greenyellow, add white, error orangered, pending darkorange, highlight aqua, kill mediumpurple, completed gray. info fg orange. prompt fg cadetblue, suggest dodgerblue. yaml key steelblue, value papayawhip. logs fg white on black, indicator dodgerblue, toggle on papayawhip, off steelblue.
- [B] Layout: header zone (cluster info left, key menu middle, ASCII logo right), then a bordered table titled `pods(all)[42]` with the count in brackets, crumbs at the bottom, `:` command prompt and `/` filter. Row status colouring encodes state (Running green, Pending yellow, Error red, Completed grey).
- Takeaway: resource-type commands (`:pods`), counts in titles, crumbs, whole-row status colouring with a cursor row inverted. The key idea for us: `:tasks`, `:machines`, `:prs` as a command grammar.

### btop / htop / bottom
- Source: https://raw.githubusercontent.com/aristocratos/btop/main/README.md [F, partial]. Default boxes `cpu mem net proc`. `rounded_corners` option. Graph symbols: braille (highest resolution), block, tty (3 symbols). bpytop/bashtop theme files, built-in "Default" and "TTY" themes, optional transparent bg. Mouse: buttons with a highlighted key letter are clickable; wheel scrolls lists. Process list can use the CPU gradient and a darkening gradient.
- [B] Each box has its title in the top border with the hotkey letter highlighted (e.g. `cpu`, `mem`, `net`, `proc` with the first letter in a different colour). Gradients green to yellow to red for load. htop: a header with meters like `[|||||||   42%]`, a function-key bar `F1Help F2Setup ...` along the bottom where the number is black on white and the label is black on cyan, selected row cyan bg, sorted column highlighted green. bottom: the same idea with widgets in a grid and `?` help.
- Takeaway: block-character meters, gradient only for quantity not for status, and the F-key bar (the original keybinding-hint bar).

### gitui
- Source: https://raw.githubusercontent.com/gitui-org/gitui/master/README.md [F, thin]. Responsive TUI, context-based help ("no need to memorize hotkeys"), vim-like key config via KEY_CONFIG.md, themes via THEMES.md, works on light and dark terminals.
- [B] Top tab strip `1 Status | 2 Log | 3 Files | 4 Stashing | 5 Stashes`, a bottom command bar listing only the keys valid for the focused pane, which changes with focus. Theme is a `theme.ron` file.
- Takeaway: the bottom hint bar must be contextual (changes on focus), not static.

### Textual (Posting, Harlequin)
- Source: https://raw.githubusercontent.com/Textualize/textual/main/src/textual/design.py [F]. Dark defaults: background `#121212`, surface `#1e1e1e`, panel = surface blended 10% towards primary plus a 4% white boost. Each colour has 3 darken and 3 lighten steps at a luminosity spread of 0.15 (steps of 0.075). `surface-active` is lightened by about 0.06, `border-blurred` darkened 0.025. Colour roles: primary, secondary, warning, error, success, accent.
- Posting: https://raw.githubusercontent.com/darrenburns/posting/main/README.md [F]. Keyboard-driven HTTP client. Request tabs, a searchable local-YAML collection tree, resizable request/response panes, JSON tree with JSONPath filter, jump mode ("press a shortcut, type a label, jump to any part of the interface"), command palette, 37 built-in themes.
- Harlequin: https://raw.githubusercontent.com/tconbeer/harlequin/main/README.md [F, thin]. "The SQL IDE for your terminal." F1 opens in-app docs, themes and keymaps are configurable. Layout (catalog / editor / results) [B].
- [B] Textual's Footer widget shows `key label` pairs, with the key in a tinted chip. Textual CSS uses `border: round $primary`, `tall`, `heavy`, `outer`, `inner`. Titles are drawn into the top border (`border-title`) with a subtitle at the bottom.
- Takeaway: derive all hover/active/disabled shades from the base surface by fixed luminosity steps; this is exactly implementable with CSS `color-mix()`. Jump mode (press a key, then a label) is a strong keyboard-first pattern for the web.

### tmux status bars
- Source: https://raw.githubusercontent.com/catppuccin/tmux/main/README.md [F]. Modules `session`, `application`, `cpu`, `ram`, `uptime`, `battery` appended to `status-right` (lengths 100). `@catppuccin_window_status_style "rounded"`. Pre-3.2 manual example: bg `#24273a`, surface_1 `#494d64`, fg `#cad3f5`, mauve `#c6a0f6`, crust `#181926`. Current window = mauve bg with crust text, other windows = surface_1 bg. https://raw.githubusercontent.com/tmux/tmux/master/CHANGES [F]: 3.8 adds built-in light and dark themes.
- [B] Classic default: full-width bar with green bg and black text, `[session] 0:zsh* 1:vim-  "hostname" 12:30 26-Nov-26`. `*` marks the current window, `-` the previous, `#` activity, `!` bell, `Z` zoomed.
- Takeaway: single-glyph state suffixes (`*`, `-`, `!`, `Z`) are compact, learnable, and let you show state without colour.

### Neovim UIs
- lualine: https://raw.githubusercontent.com/nvim-lualine/lualine.nvim/master/README.md [F]. Six sections: A (mode), B (branch, diff, diagnostics), C (filename) left; X (encoding, fileformat, filetype), Y (progress), Z (location) right. Inactive windows show only filename (C) and location (X). Colours come from the theme and vary by mode (normal/insert/visual/replace/command each a different A-section colour). Separators are font glyphs and did not survive fetch [B: `` `` rounded, `` `` powerline].
- telescope: https://raw.githubusercontent.com/nvim-telescope/telescope.nvim/master/README.md [F]. Prompt plus results plus preview. Strategies horizontal/vertical/flex; themes dropdown (centred list), cursor, ivy (bottom panel). Sizes resolve as fractions or char counts. Insert-mode keys: C-n/C-p move, CR confirm, C-x/C-v/C-t open in split/vsplit/tab, C-u/C-d scroll preview, Tab toggles selection, C-q to quickfix, `<C-/>` or `?` shows actions. [B] prompt_prefix default `> `, selection_caret default `> ` (older: `  `), rounded or square borders, three separate boxed windows (prompt, results, preview) each with a title.
- which-key: https://raw.githubusercontent.com/folke/which-key.nvim/main/README.md [F]. Popup after a 200 ms delay. Presets classic (default), modern, helix. Key then `➜` then label (default separator). Groups prefixed `+`. Padding `{1, 2}`, column min width 20, spacing 3. Keys rendered as `C`/`M`/`S`/`CR`/`Esc`/`Space`/`Tab`. Highlights: WhichKeyDesc, WhichKeyGroup, WhichKeySeparator (linked to Comment), WhichKeyIcon, WhichKeyValue.
- noice: https://raw.githubusercontent.com/folke/noice.nvim/main/README.md [F]. Command line as a centred floating popup with a per-mode icon and syntax highlighting. `mini` view: short messages bottom-right, right-aligned. Messages routed to notify/split/popup. Presets `command_palette`, `bottom_search`, `long_message_to_split`, `lsp_doc_border`.
- Takeaway: which-key = leader-key discovery panel; telescope = prompt on top of results with a preview; noice `mini` = toast spec (bottom-right, tiny, auto-dismiss).

### fzf
- Source: https://raw.githubusercontent.com/junegunn/fzf/master/README.md [F]. `--style default|full|minimal`. `--height 40% --layout reverse --border` for an inline picker. `--info inline`. `--prompt "doge> "`. `--color 'fg:#bbccdd,fg+:#ddeeff,bg:#334455,preview-bg:#223344,border:#778899'`. `--preview` with ANSI colours and a scrollable split. `ctrl-/` toggles the preview. Keys: C-j/C-k or C-n/C-p move, Enter select, Esc/C-c/C-g exit, Tab marks (multi-select), `ALT-C`, `CTRL-T`, `CTRL-R`.
- [B] Defaults: pointer `>` in the current row, marker `>` (multi-select, shown in the left gutter), info line `  12/340` (matches/total) under the prompt, prompt `> `, matched characters highlighted green (`hl`), current row bg dark grey (`bg+` `#262626`), the current row has bold text.
- Takeaway: `12/340` match counter, `>` pointer in a 2-char gutter, highlighted matched characters, `ctrl-j/k` navigation.

### Charm (bubbletea / gum / lipgloss)
- gum: https://raw.githubusercontent.com/charmbracelet/gum/main/README.md [F]. Spinner types: line, dot, minidot, jump, pulse, points, globe, moon, monkey, meter, hamburger. Styling by flags or `GUM_<COMMAND>_<OPTION>` env vars. Examples use ANSI-256 codes 212 (pink), 57, 99 (purple), 240 (grey), 255, plus hex. `filter` is fuzzy with Tab/ctrl+space to select. `confirm` is Yes/No. Prompt example `"* "`.
- lipgloss: https://raw.githubusercontent.com/charmbracelet/lipgloss/master/README.md [F]. Border constructors `NormalBorder()`, `RoundedBorder()`, `ThickBorder()`, `DoubleBorder()` (glyphs not listed in README [B: `┌─┐│└┘`, `╭─╮│╰╯`, `┏━┓┃┗┛`, `╔═╗║╚╝`]). Colours as ANSI-256 `"63"` (purple) and `"228"` (yellow), hex, gradient via `BorderForegroundBlend` (`#FF0000` to `#0000FF`). Intro example text `#FAFAFA` on `#7D56F4`. `lipgloss.LightDark` for adaptive colours.
- [B] Charm look = saturated pink/purple on dark, rounded borders, padded blocks with a coloured chip title (`#FAFAFA` on `#7D56F4`), spinners and `✓` / `✗` result lines. It reads friendly, not hacker. We borrow the chip and the spinner, not the palette.

### Palette references used for hex
- Catppuccin Mocha [F, https://raw.githubusercontent.com/catppuccin/catppuccin/main/README.md]: base `#1e1e2e`, mantle `#181825`, crust `#11111b`, text `#cdd6f4`, subtext0 `#a6adc8`, subtext1 `#bac2de`, overlay0 `#6c7086`, overlay1 `#7f849c`, overlay2 `#9399b2`, surface0 `#313244`, surface1 `#45475a`, surface2 `#585b70`, green `#a6e3a1`, red `#f38ba8`, yellow `#f9e2af`, blue `#89b4fa`, mauve `#cba6f7`, peach `#fab387`, teal `#94e2d5`.
- Tokyo Night [F, https://raw.githubusercontent.com/folke/tokyonight.nvim/main/extras/lua/tokyonight_night.lua]: bg `#1a1b26`, bg_dark `#16161e`, bg_highlight `#292e42`, fg `#c0caf5`, fg_dark `#a9b1d6`, comment `#565f89` (only 2.76:1 on bg), blue `#7aa2f7`, cyan `#7dcfff`, green `#9ece6a`, orange `#ff9e64`, red `#f7768e`, magenta `#bb9af7`, yellow `#e0af68`.
- Dracula [F, https://raw.githubusercontent.com/dracula/dracula-theme/main/README.md]: bg `#282a36`, current line `#44475a`, fg `#f8f8f2`, comment `#6272a4`, cyan `#8be9fd`, green `#50fa7b`, orange `#ffb86c`, pink `#ff79c6`, purple `#bd93f9`, red `#ff5555`, yellow `#f1fa8c`.
- Fetched stock tools that returned 404 (not used): btop default.theme paths, k9s internal skin.

### ui-ux-pro-max skill (local) and fit assessment
Queries run: style "terminal hacker developer tool dark monospace", "cyberpunk terminal", "retro CRT", "brutalist dev tool"; ux "command palette"; color "developer tool dark terminal"; typography "developer tool terminal monospace"; `--design-system` for "terminal hacker developer tool dark monospace" (project "Concierge").
- Style hits: Cyberpunk UI (`#00FF00` / `#FF00FF` / `#00FFFF` on `#0D0D0D`, glow, glitch, scanlines), Retro-Futurism (CRT scanlines, neon, glitch), Dark Mode OLED, Pixel Art, Brutalism (`#FF0000` / `#0000FF` / `#FFFF00`, 0px corners, instant transitions). Its own Retro-Futurism record rates accessibility risk "high". Verdict: cyberpunk, retro-futurism, pixel-art and brutalism are the gimmick end; we take from them only "0px or small radius, instant transitions, optional faint scanline, monospace" and reject neon glow, glitch and saturated magenta.
- UX hit for "command palette": 0 results (no guideline for it; we rely on the product research above).
- Colour hit "Developer Tool / IDE": primary `#1E293B`, bg `#0F172A`, fg `#F8FAFC`, accent `#22C55E`, muted fg `#94A3B8`, border `#475569`, destructive `#EF4444`. Usable as a sanity baseline (slate plus run-green), but slate-blue backgrounds read "SaaS dashboard" more than "terminal"; our palette A uses a more neutral near-black.
- Typography hit "Terminal CLI Monospace": JetBrains Mono only. Its note says weight 400 only ("bold ruins mono character"), strict sizes 12/14/16, line-height 1.2x "for density". Verdict: single-family mono is good; weight 400/500/600 should be allowed (bold is our primary hierarchy tool, see motifs); line-height 1.2 is too tight for reading chat prose and should be 1.5 for prose and 1.35 for dense rows. Alternative "Developer Mono" (JetBrains Mono + IBM Plex Sans) is the better fit for our long prose messages.
- `--design-system` output: pattern "FAQ/Documentation Landing" (hero with search bar, popular categories, FAQ accordion, contact CTA). Irrelevant: we are building an app shell, not a landing page. Ignored. Its style (Dark Mode OLED), colours and font were reasonable, but they are the generic dev-tool defaults. The skill's checklist items that do apply: no emoji as icons, visible focus, reduced-motion, 150-300 ms transitions (we override to 0-120 ms), cursor-pointer.

---

## 2. The 15 most reusable visual motifs (CSS recipes)

Shared tokens used below (palette A, section 3): `--bg:#0b0e11; --panel:#12161b; --raised:#1a2027; --line:#2b333c; --text:#d5dbe1; --dim:#8b96a2; --faint:#5d6773; --accent:#4ade80; --blue:#60a5fa; --amber:#fbbf24; --red:#f87171; --violet:#a78bfa; --cyan:#22d3ee; --sel:#1c3a2a`.
Font: `font-family:"JetBrains Mono","Berkeley Mono","SF Mono",ui-monospace,Menlo,monospace; font-size:13px; line-height:1.4; font-variant-ligatures:none; font-feature-settings:"zero" 1` (slashed zero helps IDs and SHAs).

1. **Title-in-border panel (lazygit, k9s, btop, Textual border-title).** Panel with a 1px border, the title sits on the top border line over a bg patch.
   `.panel{position:relative;border:1px solid var(--line);border-radius:4px;background:var(--panel)} .panel>h2{position:absolute;top:-.7em;left:10px;margin:0;padding:0 6px;background:var(--bg);font:500 11px/1.4 var(--mono);color:var(--dim);letter-spacing:.04em;text-transform:lowercase}` Append a count: `tasks [12]` with the number in `--text`. Index prefix as in lazygit: `[1] tasks`.
2. **Focus = coloured border, not glow (lazygit green bold).** `.panel:focus-within{border-color:var(--accent)} .panel:focus-within>h2{color:var(--accent);font-weight:600}`. Unfocused panes keep `--line`. No box-shadow.
3. **Inverse selected row (k9s cursor, htop, fzf `bg+`).** Selected row: `background:var(--sel); box-shadow:inset 2px 0 0 var(--accent); color:var(--text)`. For the strongest variant (a single active row), full inverse: `background:var(--accent);color:var(--bg);font-weight:600`. Use full inverse only on the command-palette row and the status-bar mode chip, never on table rows.
4. **Gutter pointer `>` (fzf, telescope).** Each list row has a 2ch gutter: `.row::before{content:" ";width:2ch;display:inline-block;color:var(--accent)} .row[aria-selected=true]::before{content:">"}`. Multi-select marker: `+` in the same gutter.
5. **Dim / bold / inverse as the 3-level hierarchy (k9s menu `dim`, lazygit selected `bold`).** Primary `color:var(--text);font-weight:500`; secondary `color:var(--dim)`; metadata (ids, timestamps) `color:var(--dim);font-size:12px`; emphasis `font-weight:600` (not colour); inverse for the one thing that is "now". Never use more than three text colours in one row.
6. **Bottom key-hint bar, contextual (lazygit bottom line, gitui, htop F-keys).** Fixed 24px bar: `.keys{display:flex;gap:14px;padding:0 10px;font-size:12px;color:var(--dim);border-top:1px solid var(--line)} .keys kbd{color:var(--text);background:var(--raised);border:1px solid var(--line);border-radius:3px;padding:0 5px;font:inherit} .keys span{white-space:nowrap}`. Content changes with the focused pane: `<kbd>j</kbd><kbd>k</kbd> move  <kbd>enter</kbd> open  <kbd>a</kbd> approve  <kbd>?</kbd> help`. Show at most 6 hints; the rest live behind `?`.
7. **Status-line segments (lualine A/B/C | X/Y/Z, tmux).** 24px bar, left = mode/context chip, middle = path/breadcrumb, right = connection and counters. Chip: `.chip{background:var(--accent);color:var(--bg);font-weight:600;padding:0 8px}`; other segments `padding:0 10px;border-left:1px solid var(--line);color:var(--dim)`. Separators are CSS borders or a literal `│` (U+2502), never powerline glyphs (they need patched fonts).
8. **Single-glyph status marks (tmux `* - ! Z`, k9s status colours).** Fixed 1ch status glyph column, always paired with text so colour is never the only signal: `●` running (accent), `○` queued (dim), `◐` waiting on you (amber), `✓` done (accent), `✗` failed (red), `!` needs attention (amber, bold), `⏸` paused (dim). Whole-row tinting only for failures: `background:color-mix(in srgb,var(--red) 8%,transparent)`.
9. **Prompt motif and cursor (shell prompt, Ghostty cursor styles, Warp input).** Prompt prefix `›` or `$` in `--accent`, then the input. Block cursor via `caret-color:var(--accent)` plus a custom caret: `.cursor{display:inline-block;width:1ch;height:1.2em;background:var(--accent);animation:blink 1.06s steps(1) infinite} @keyframes blink{50%{opacity:0}}`; blinking off under `prefers-reduced-motion` and when the input is unfocused (then `background:transparent;outline:1px solid var(--accent)`, the hollow block).
10. **Block per turn (Warp blocks).** One chat turn = one block, with a 2px left rule coloured by role and a hairline between turns: `.turn{border-left:2px solid var(--line);padding:6px 0 6px 12px;border-bottom:1px solid var(--line)} .turn.you{border-left-color:var(--blue)} .turn.concierge{border-left-color:var(--accent)} .turn.fail{border-left-color:var(--red)}`. Role label is a one-word dim prefix (`you`, `concierge`, `m1`), no avatars or bubbles.
11. **Live log tail (k9s logs, lazydocker, lazygit command log).** `.log{font-size:12px;line-height:1.35;background:var(--bg);overflow:auto;contain:content}` with line prefix `12:03:41` in `--faint`... (use `--dim` for readable timestamps; `--faint` only for line numbers), stream tag `[stdout]`/`[stderr]` (stderr in `--red`), a `▌` follower indicator at the bottom, and a `follow: on` toggle in the header (k9s toggle-on lighter, toggle-off dimmer). Auto-scroll only if scrolled to the bottom; show `↓ 14 new` chip otherwise.
12. **Progress as text meters (htop meters, btop graphs, gum spinners).** `[████████░░░░] 62%`: use block chars `█` (full), `▓▒░`, eighths `▏▎▍▌▋▊▉` for sub-cell precision, in a 12-20ch fixed-width span; colour `--accent` filled, `--line` empty. Indeterminate: braille spinner frames `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` at 80 ms (`steps(10)` on a `content` animation), or `|/-\`. Sparkline: `▁▂▃▄▅▆▇█`.
13. **Fuzzy command palette (telescope, fzf, noice, Zed).** Centred 640px, top at 15vh, `border:1px solid var(--line)`, `background:var(--panel)`, backdrop `rgba(0,0,0,.5)` no blur. Prompt row `> ` then input, right-aligned counter `12/340` (fzf), results with the gutter pointer, matched characters `color:var(--accent);font-weight:600`, right-aligned key hint per result in `--dim`, preview pane optional on the right (telescope). Prefix grammar: `>` commands, `@` machines, `#` tasks/PRs, `/` search in transcript.
14. **Which-key hint popup after a leader key (which-key.nvim).** After pressing `g` or `Space` wait 200 ms, then show a bottom-left grid: `.wk{display:grid;grid-template-columns:repeat(3,minmax(20ch,1fr));column-gap:3ch;padding:8px 12px;background:var(--raised);border:1px solid var(--line)}` Each cell `<kbd>t</kbd> ➜ tasks` (use `→`), groups as `+machines` in `--violet`. Closes on Esc or any non-prefix key.
15. **Toast as one-line message, bottom-right (noice `mini`, tmux message).** `.toast{position:fixed;right:12px;bottom:36px;max-width:56ch;padding:4px 10px;background:var(--raised);border:1px solid var(--line);border-left:2px solid var(--accent);font-size:12px}` Format `✓ PR #214 opened  acme/api  [enter] view`. Auto-dismiss 5 s, 8 s for errors, never auto-dismiss something requiring action; pause on hover; max 3 stacked; also appended to a `:messages` history.

Box-drawing, if used decoratively (empty states, headers only, never for layout): single `┌─┐│└┘├┤┬┴┼`, rounded `╭─╮│╰╯`, heavy `┏━┓┃┗┛`, double `╔═╗║╚╝`, dashes `┄┈╌`, tree `├─ └─ │`. Rule: real layout uses CSS borders so selection, copy and screen readers work; glyphs only in `aria-hidden` decoration or in pre-formatted output.

---

## 3. Three candidate palettes

Contrast = WCAG 2.x ratio, computed. "On bg" is the accent used as text on the page background; "bg on accent" is dark text on an accent-filled chip. Thresholds: 4.5 text, 3.0 large text and UI components.

### A. Graphite / Phosphor (recommended default; neutral near-black, green accent)
| Token | Hex | On bg | On panel |
|---|---|---|---|
| bg | `#0b0e11` | n/a | n/a |
| panel | `#12161b` | | |
| raised | `#1a2027` | | |
| border | `#2b333c` | 1.51 | 1.42 |
| text | `#d5dbe1` | 13.87 | 13.01 |
| dim | `#8b96a2` | 6.43 | 6.04 |
| faint (decoration only) | `#5d6773` | 3.37 | 3.16 |
| accent green | `#4ade80` | 11.11 | 10.42 |
| blue | `#60a5fa` | 7.61 | 7.14 |
| amber | `#fbbf24` | 11.59 | 10.88 |
| red | `#f87171` | 7.00 | 6.57 |
| violet | `#a78bfa` | 7.11 | 6.67 |
| cyan | `#22d3ee` | 10.71 | 10.05 |
- selection bg `#1c3a2a` with text `#d5dbe1` = 8.92. Dark text on green fill (`#0b0e11` on `#4ade80`) = 11.11.

### B. Mocha Ink (Catppuccin Mocha, softer, familiar to editor users)
bg `#11111b` (crust), panel `#181825`, raised `#1e1e2e`, border `#313244`, text `#cdd6f4`, dim `#a6adc8`, faint `#6c7086`, accent `#a6e3a1`, blue `#89b4fa`, amber `#f9e2af`, red `#f38ba8`, violet `#cba6f7`, cyan `#94e2d5`, selection `#313244`.
- text on bg 12.97 (panel 12.14); dim 8.42 (7.89); faint 3.84 (3.59, decoration only); accent 12.61 (11.81); blue 8.91; amber 14.76; red 8.10; violet 9.23; cyan 12.59; border 1.49.
- selection: text on `#313244` = 8.69. Dark text on green fill = 12.61.
- Reference: Mocha text on base `#1e1e2e` = 11.34; overlay0 `#6c7086` on base = 3.36.

### C. Amber Phosphor (warm, the retro-terminal feel with the least glare)
bg `#100d08`, panel `#17130c`, raised `#1f1a11`, border `#3a3122`, text `#e6dcc3`, dim `#a0937a`, faint `#6e634f`, accent `#ffb000`, blue `#7ab8ff`, amber-2 `#ffd166`, red `#ff6b5e`, violet `#c49bff`, cyan `#5fd7c8`, selection `#3a2c0a`.
- text on bg 14.21 (panel 13.56); dim 6.42 (6.12); faint 3.29 (3.14, decoration only); accent 10.58 (10.10); blue 9.35; amber-2 13.45; red 6.94; violet 8.75; cyan 11.12; border 1.52.
- selection: text on `#3a2c0a` = 9.96. Dark text on amber fill = 10.58.
- Caveat: accent amber collides with the "waiting" status colour, so status amber must change to `#ffd166` plus a distinct glyph, and the success colour must be cyan or green.

Notes on the numbers:
- All three pass 4.5 for text, dim and every status colour. `faint` fails 4.5 in all three (3.1 to 3.8), so it may only be used for line numbers, separators and disabled items, never for readable text. Reference palettes have the same trap: Tokyo Night comment `#565f89` on bg = 2.76, Zed comment `#5d636f` = 2.32, so do not copy "comment grey" for real content.
- Borders are 1.4 to 1.5:1 by design (decorative hairlines). The focused border (accent, > 10:1) satisfies the 3:1 non-text rule; the unfocused hairline is acceptable because every row also has text and a glyph. If a control is only identifiable by its border (input boxes), use `#3d4753` (about 2.0) or add a bg fill difference, and rely on the focus ring for the 3:1.
- Reference checks: pure Matrix green `#00ff00` on `#0d0d0d` = 14.16 (passes but vibrates and fatigues; it is the skill's cyberpunk suggestion). One Dark fg `#abb2bf` on `#282c34` = 6.57.

---

## 4. Eight things that look hacker but hurt usability

1. **Neon glow and text-shadow on body text** (skill's cyberpunk/retro style: `text-shadow:0 0 10px`). Blurs letterforms, halation on OLED, and cuts effective contrast. Allow glow only on a single 1-2px focus ring, if at all.
2. **Pure `#00ff00` on `#000` everywhere.** 15:1 on paper but fatiguing and it makes every status look the same. Use a desaturated green (`#4ade80`) as an accent, not the text colour.
3. **Scanline / CRT / flicker / curvature overlays.** Moiré, reduced text sharpness, GPU cost, and motion sickness risk; ignores `prefers-reduced-motion`. If kept, make it a 3% static overlay that is off by default.
4. **Typewriter / character-by-character reveal and fake boot sequences.** Slows reading of agent output and delays access; people read faster than 60 cps. Stream real tokens as they arrive; no artificial delays; never replay an animation on revisit.
5. **Glitch / chromatic-aberration animations and skew.** Distracting while reading logs, trips vestibular triggers; instant state changes are better (0 to 120 ms).
6. **ASCII-art box layout as the real layout.** Not selectable or copyable cleanly, breaks at non-integer zoom or in proportional fallback fonts, unusable with screen readers, and wrapping destroys it on mobile. Real layout in CSS; ASCII only as `aria-hidden` decoration.
7. **Powerline/Nerd Font glyphs without fallbacks.** Missing glyph tofu boxes (``) on any machine without a patched font; lualine/tmux themes assume a patched font. Use CSS or plain Unicode (`│ ● ✓ → ▸`).
8. **Colour-only status and tiny, low-contrast "dim" text.** A red/green dot without text excludes colour-blind users (about 8% of men), and `faint` grey (3.2:1) fails WCAG 4.5. Always pair a glyph and a word with the colour; keep 12px as the minimum size.
Honourable mentions: vim-only keybindings without a mouse path or visible hints (undiscoverable), hijacking browser shortcuts (Cmd+L, Cmd+T, Cmd+W, Cmd+R), the skill's suggested line-height 1.2 (cramped for prose), a fixed 100% black bg with white text at maximum size causing glare, and a custom cursor that replaces the system cursor (skill's "interactive cursor" style).

---

## 5. Recommended "dev-native skin" spec

Principles: dark-first, one monospace family, 1px hairlines, 0 to 4px radius, no shadows or gradients (one exception: a 12% black overlay under modals), instant state changes (0 to 120 ms ease-out, none under reduced motion), keyboard-first with a visible hint for every action, text paired with a glyph for every state. Light theme: invert the surface scale (`#fafaf7` bg, `#ffffff` panel, `#e3e3dc` border, `#1c2128` text, accent `#15803d`; verify 4.5:1), same structure.

### Type and spacing
- Font: JetBrains Mono (fallbacks above) for everything; optional IBM Plex Sans for long concierge prose only (switchable `--prose` token). Sizes 11 (labels/meta), 12 (dense rows, logs, hints), 13 (default UI and prose), 15 (empty-state headings, palette input), 18 (page title). Weights 400 body, 500 primary names, 600 emphasis. Line height 1.5 for prose, 1.35 for rows and logs. Letter-spacing 0 (labels `.04em` lowercase).
- Grid: 4px base. Row height 28px (dense) and 32px (default). Panel padding 12px. Gaps 8px. Column gutter 2ch for the pointer. Max prose measure 80ch.
- Radius: 3px controls, 4px panels, 0 for the status bar and table cells. Focus ring: `outline:2px solid var(--accent);outline-offset:1px` (always visible on `:focus-visible`).

### Shell layout (desktop >= 1024px)
```
┌ top bar 32px ─────────────────────────────────────────────────────────┐
│ concierge ▸ acme/api ▸ task-214        ⌘K search   m1● m2○   [?]      │
├ nav 200px ─┬ main (chat transcript, blocks) ──────┬ side 360px (opt.) ┤
│ [1] chat   │ you     refactor the auth module     │ [2] tasks [4]     │
│ [2] tasks  │ concierge  ▸ delegated to m1 …       │ ● 214 auth  m1    │
│ [3] machines│ ...                                  │ ◐ 213 docs  m2    │
│ [4] prs    │                                       │                   │
│            ├───────────────────────────────────────┤                   │
│            │ › prompt bar                          │                   │
├ status bar 24px ──────────────────────────────────────────────────────┤
│ [NORMAL] acme/api  2 running  1 waiting │ m1 ● m2 ○ │ 12:04 │ ? keys   │
└───────────────────────────────────────────────────────────────────────┘
```
Below 768px: nav becomes a bottom segmented bar (4 items), side panel becomes a route, status bar keeps only chip + one counter. Touch targets 44px, hint bar hidden.

### Nav
- Left rail, 200px, `background:var(--bg)`, 1px right border. Items are text rows `[1] chat`, with the index in `--dim`, label in `--text`, count in `[n]` `--dim`. Current: `background:var(--sel);box-shadow:inset 2px 0 0 var(--accent)`, label weight 600. Number keys `1-4` (when not typing) or `g` then letter jump. No icons; no collapse animation. Section headers lowercase `--faint`-free: use `--dim` 11px with `.04em` spacing.
- Top bar: breadcrumb with `▸` separators (current segment in `--text`, parents `--dim`), `⌘K` hint chip on the right, machine presence dots.

### Rows (tasks, machines, PRs, lists)
- Grid columns: `2ch pointer | 2ch status glyph | name (flex, truncates with …) | meta (dim, 12px) | right-aligned age`. Hover `background:var(--raised)`. Selected as motif 3 and 4. Row actions appear on selection as a trailing hint `[a] approve [x] cancel`, not as buttons on every row. Failure rows get the red 8% tint. Zebra striping: none.
- Task row example: `> ● 214  refactor auth module   m1  acme/api  feat/auth-214   2m`.

### Pills (state and labels)
- `.pill{display:inline-flex;gap:4px;padding:0 6px;height:18px;border:1px solid currentColor;border-radius:3px;font-size:11px;line-height:16px;text-transform:lowercase}` Outline only (no fill) by default: `● running` accent, `◐ waiting` amber, `✓ merged` violet, `✗ failed` red, `○ queued` dim. Bracket variant for dense tables: `[running]` as plain text, same colours. Fill (inverse) pill reserved for the single "needs you" item: `background:var(--amber);color:var(--bg)`.
- Label pills (branch, repo): `border-color:var(--line);color:var(--dim)`.

### Status bar (bottom, 24px, always visible)
- Left chip = mode/context (`NORMAL`, `INSERT` when typing in the prompt, `PALETTE`), filled accent, bold, dark text. Segments after it separated by 1px lines: repo, running/waiting counts (`2 running 1 waiting` with glyphs), then right side: machine presence (`m1 ● m2 ○`), connection (`● online` / `○ reconnecting…` amber), clock or latency, `? keys`. Hidden hint text is in the key-hint bar immediately above it or merged when width is tight. Colours: bar bg `var(--panel)`, top border `--line`, text `--dim`.

### Prompt bar (docked bottom of main)
- 1px top border, bg `--panel`, multi-line textarea (auto-grows to 8 lines), prefix `›` in accent (changes to `!` amber when the next send will execute against a machine, `/` when typing a command). Right side hints: `⏎ send  ⇧⏎ newline  ⌘K palette  @ machine  / cmd`. Block cursor per motif 9. Autocomplete popup opens upward as a fzf-style list with pointer and match highlighting. Slash and at-mentions: `/` commands, `@m1` machines, `#214` tasks. Esc blurs and returns to NORMAL mode where single-key shortcuts work (`j/k`, `g t`, `?`). Disabled state while sending: prefix becomes a braille spinner and the field stays editable for queued follow-ups.

### Tables
- Header row: 11px lowercase `--dim`, bottom border 1px, sorted column marked `▾` / `▴` in accent (k9s sorter motif). Cells `padding:0 8px`, tabular numerals (`font-variant-numeric:tabular-nums` is moot in mono but kept), numbers right-aligned, ids and SHAs in `--dim` truncated to 7 chars, the full value on copy (click or `y`). Title with count `prs [7]` on the panel border. Filter with `/` (inline filter input appears in the title border like k9s), `esc` clears. Sticky header. Empty cells show `-`. Sorting keys `s` then column letter, shown in the hint bar.

### Empty states
- Left-aligned in the panel, not centred, no illustration. 15px heading in `--text`, 12px `--dim` explanation, then 1 to 3 copyable command lines in a bordered block with a `$` prefix and a `[c] copy` hint.
```
no machines connected
Install the machine app, then run:

  $ concierge machine pair          [c] copy
  waiting for machine ▌

[n] new task disabled until a machine is online
```
- Use a live waiting indicator (spinner or blinking cursor) only when something is genuinely being waited on. Empty list of PRs: `no pull requests yet. tasks you delegate show up here when m1 opens one.` plus `[g t] go to tasks`.

### Toasts
- Motif 15. Positions bottom-right above the status bar; success `✓` accent left rule, info `i` blue, warning `!` amber, error `✗` red with persistent until dismissed (`esc`). Always include one action hint when relevant (`[enter] view PR`). History reachable through `:messages` or `g m`. `role="status"` (polite) for success and info, `role="alert"` for errors. Never covers the prompt bar or key hints.

### Keyboard model
- Global: `⌘K` or `Ctrl+K` palette; `?` key map overlay (which-key style); `g` leader (`g t` tasks, `g m` machines, `g p` PRs, `g c` chat); `1-4` panels; `j/k` or arrows in lists; `enter` open; `esc` back/blur; `/` filter; `y` copy; `a` approve; `x` cancel. Do not capture `Cmd/Ctrl+L, T, W, R, N`. Single-key shortcuts are disabled while any text input is focused (and the status chip shows `INSERT`). All shortcuts must also be reachable by mouse and shown in the palette with their keys. Focus order follows visual order; `Tab` is never trapped.

### Motion and accessibility
- Transitions: 0 ms for selection and focus; 100-120 ms opacity for toasts and palette; spinner 80 ms frames; cursor blink 1.06 s, all disabled or static under `prefers-reduced-motion`. Contrast per section 3; status always glyph plus word; minimum text 12px; zoom to 200% without horizontal scroll; `aria-live` for the log tail (polite, throttled) and toasts; `aria-hidden` on decorative glyphs and ASCII art.

### Optional flavour (cheap, non-gimmicky)
- Logo/wordmark `concierge_` with a blinking underscore (static for reduced motion). `:q`-style command grammar in the palette (`:tasks`, `:machines`, `:prs`). Version/commit string in the status bar. A `--faint` line-number column in logs. Per-machine colour from a fixed 6-colour list (blue, violet, cyan, amber-2, pink, green) used only for the machine tag text, with the glyph and name still shown.

---

## Appendix: source-confidence summary
[F]: lazygit Config.md, lazydocker README, k9s stock.yaml, btop README (partial), Ghostty reference (partial), Zed one.json, Textual design.py, Posting README, Harlequin README (thin), lualine, telescope, which-key, noice, gitui (thin), fzf README, gum README, lipgloss README, Tabby README, Catppuccin Mocha, Catppuccin tmux, Tokyo Night, Dracula, tmux CHANGES (partial), Warp terminal page (thin), Kitty conf (partial), ui-ux-pro-max local data.
[B]: Warp blocks, htop F-key bar, btop box titles with highlighted hotkeys, WezTerm tab bar details, Kitty tab bar styles, lazygit/lazydocker panel layouts, fzf default pointer/marker/info colours, tmux default green status bar, lualine glyph separators, telescope prompt prefix, gitui tab strip, Charm look-and-feel, Posting/Harlequin footer layout.
[S]: none (no WebSearch calls were made; all sources were fetched directly).
Unfetchable (404): btop default theme file, k9s internal skin.yaml path, kitty/wezterm sections beyond the truncated range. Recommend verifying the [B] items with screenshots before treating them as fact.
