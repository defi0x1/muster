# Dev-native visual system (plain HTML/CSS, dark-first, optional light)

Evidence tags: [F] fetched this session, [S] search snippet only, [B] background knowledge, unverified. Contrast figures are WCAG 2.x relative-luminance ratios computed by script (`scratchpad/cr.py`, `pal.py`, `fix.py`); they are measured, not claimed.

Caveat on provenance: hex values for Tokyo Night, Catppuccin, Dracula, Nord, Gruvbox, Kanagawa, Everforest, Solarized, Rose Pine, One Dark, GitHub, Ayu, Vesper, Zenburn come from the sources listed in section 10. Several (Rose Pine, GitHub, One Dark, Zenburn, Ayu, Vesper) come from the third-party `chromata` Rust crate port, not the theme authors' own repos, so treat them as [F]-via-port. Ayu foreground differs between ports (#CBCCC6 vs #CCCAC2) [S].

---

## 1. Survey of editor/terminal palettes: contrast on their own background

fg = main text; comment = the theme's "muted" colour, the thing devs are tempted to reuse as secondary text. "Accents <4.5" = accents that fail AA for normal text on that theme's bg.

| Theme | bg | fg/bg | comment/bg | worst accent | accents <4.5:1 |
|---|---|---|---|---|---|
| Tokyo Night | #1a1b26 | 10.59 | 2.76 FAIL | red #f7768e 6.46 | none |
| Catppuccin Mocha | #1e1e2e | 11.34 | 3.36 | red #f38ba8 7.08 | none |
| Catppuccin Latte (light) | #eff1f5 | 7.06 | 2.30 FAIL | yellow #df8e1d 2.31 | blue, teal, green, peach, yellow |
| Rose Pine | #191724 | 13.39 | 3.42 | pine #31748f 3.38 | pine |
| Dracula | #282a36 | 13.36 | 3.03 | red #ff5555 4.53 | none |
| Nord | #2e3440 | 9.25 | 1.69 FAIL | red #bf616a 3.05 | orange, red, purple |
| Gruvbox dark | #282828 | 10.75 | 4.02 | red #fb4934 4.29 | red |
| One Dark | #282c34 | 6.57 | 2.32 FAIL | red #e06c75 4.38 | red |
| GitHub Dark | #0d1117 | 12.26 | 6.15 AA | red #f85149 5.65 | none |
| Kanagawa | #1F1F28 | 11.26 | 3.33 | autumnRed #C34043 3.22 | red, autumnRed |
| Everforest dark | #2d353b | 7.38 | 3.84 | red #e67e80 4.55 | none |
| Solarized dark | #002b36 | 4.75 | 2.79 FAIL | red #dc322f 3.25 | red, blue, violet, orange |
| Vesper | #101010 | 8.77 | 2.36 FAIL | teal #60a0a0 6.37 | none |
| Zenburn | #3f3f3f | 7.60 | 3.59 | err #e37170 3.44 | red, green, purple |
| Ayu Mirage | #1f2430 | 9.60 | 2.69 FAIL | red #ff3333 4.27 | red |
| Ayu Dark | #0a0e14 | 9.03 | 3.53 | red #ff3333 5.32 | none |

Findings
- Only GitHub Dark's comment colour (#8b949e) passes AA. Every other theme's comment colour is 1.7-4.0:1. Rule: never reuse a theme's "comment" as text-3; lift it until it measures >=4.5:1 on the surface it sits on.
- Nord, Solarized, One Dark, Zenburn and Kanagawa have reds/oranges that fail 4.5:1 on their own bg; do not use their stock red as the `failed` text colour.
- Pastel themes (Tokyo Night, Catppuccin Mocha, Everforest, Rose Pine, Ayu Dark) have every accent above 4.5:1, so they transplant directly into status colours. Their weak spot is only the muted/comment tone.
- Light variants of pastel palettes fail badly: Latte accents (e.g. green #40a02b, peach #fe640b) are below 4.5:1 on its base. For light mode, darken status colours (see GitHub Light's #116329 / #9a6700 / #cf222e [F via port]) rather than reusing Latte accents.

Which accents read well as status colours (dark)
- Amber/yellow (needs-you): Tokyo #e0af68 (8.99), Mocha #f9e2af (13.8), GitHub #e3b341 (9.72), Gruvbox #fabd2f (8.69). All strong; amber is the most legible hue on dark.
- Red (failed): best are Mocha #f38ba8 (7.08), Tokyo #f7768e (6.46), GitHub #f85149 (5.65). Avoid pure-saturated #ff3333/#dc322f/#fb4934 as text (4.3 or lower on several bgs).
- Blue (working): #7aa2f7, #89b4fa, #58a6ff all 6.8-8.4:1.
- Green (ready): #9ece6a, #a6e3a1, #3fb950 (GitHub) all > 7.
- Violet (asleep): #bb9af7, #cba6f7, #d2a8ff all ~7.5-8.6:1.
- Grey (offline): has to be the one status that is lower-chroma, but still >=4.5:1 as text.

---

## 2. Recommended palettes and token mapping

Tokens: `bg-canvas` (page), `bg-surface` (cards/panels), `bg-raised` (popovers, hover rows, chips), `text-1/2/3`, `border`, `accent`, six statuses.
Contrast columns are on canvas / surface / raised, in that order.

### 2A. dev-native dark (primary, custom; lineage: GitHub Dark neutrals + Vesper restraint + Tokyo cool tint)

| Token | Hex | Contrast (canvas / surface / raised) |
|---|---|---|
| bg-canvas | #0c0f13 | n/a |
| bg-surface | #12161c | n/a |
| bg-raised | #1a2029 | n/a |
| text-1 | #dde4ee | 15.01 / 14.18 / 12.79 |
| text-2 | #a0abbc | 8.27 / 7.82 / 7.05 |
| text-3 | #7c889b | 5.35 / 5.06 / 4.56 |
| border (decorative divider) | #2a3342 | 1.51 / 1.43 (decorative, exempt) |
| border-strong (control edges) | #65738a | 4.00 / 3.78 / 3.41 (passes 1.4.11 3:1) |
| accent | #5eead4 | 12.98 / 12.27 / 11.07; on-accent #0c0f13 on accent = 12.98 |
| needs-you | #f5b94a | 10.90 / 10.30 / 9.29 |
| failed | #ff6b78 | 6.98 / 6.59 / 5.95 |
| working | #6cb2ff | 8.64 / 8.17 / 7.37 |
| ready | #7ee08a | 11.81 / 11.16 / 10.07 |
| asleep | #a99aee | 7.81 / 7.38 / 6.66 |
| offline | #7c889b | 5.35 / 5.06 / 4.56 |

### 2B. Tokyo Night mapping (cool, popular, slightly blue-violet)

| Token | Hex | Contrast (canvas / surface / raised) |
|---|---|---|
| bg-canvas | #16161e (bg_dark) | n/a |
| bg-surface | #1a1b26 (bg) | n/a |
| bg-raised | #292e42 (bg_highlight) | n/a |
| text-1 | #c0caf5 | 11.14 / 10.59 / 8.32 |
| text-2 | #a9b1d6 | 8.52 / 8.10 / 6.36 |
| text-3 | #8089b3 (lifted; stock comment #565f89 is 2.76) | 5.26 / 5.00 / 3.93 (do not use on raised) |
| border | #3b4261 | 1.83 / 1.74 |
| accent | #7dcfff | 10.48 / 9.96 / 7.83 |
| needs-you | #e0af68 | 8.99 / 8.55 / 6.72 |
| failed | #f7768e | 6.80 / 6.46 / 5.08 |
| working | #7aa2f7 | 7.14 / 6.79 / 5.33 |
| ready | #9ece6a | 9.84 / 9.35 / 7.35 |
| asleep | #bb9af7 | 7.77 / 7.39 / 5.81 |
| offline | #8089b3 | 5.26 / 5.00 / 3.93 |

### 2C. Catppuccin Mocha mapping (warm-pastel, soft)

| Token | Hex | Contrast (canvas / surface / raised) |
|---|---|---|
| bg-canvas | #181825 (mantle) | n/a |
| bg-surface | #1e1e2e (base) | n/a |
| bg-raised | #313244 (surface0) | n/a |
| text-1 | #cdd6f4 | 12.14 / 11.34 / 8.69 |
| text-2 | #a6adc8 | 7.89 / 7.37 / 5.65 |
| text-3 | #9399b2 (overlay2; stock comment #6c7086 is 3.36) | 6.22 / 5.81 / 4.45 |
| border | #45475a | 1.92 / 1.80 |
| accent | #94e2d5 | 11.79 / 11.01 / 8.44 |
| needs-you | #f9e2af | 13.81 / 12.91 / 9.89 |
| failed | #f38ba8 | 7.58 / 7.08 / 5.43 |
| working | #89b4fa | 8.34 / 7.79 / 5.97 |
| ready | #a6e3a1 | 11.81 / 11.03 / 8.46 |
| asleep | #cba6f7 | 8.64 / 8.07 / 6.19 |
| offline | #9399b2 (overlay1 #7f849c is 4.75/4.44/3.40) | 6.22 / 5.81 / 4.45 |

### 2D. dev-native light (derived from GitHub Light neutrals [F via port] with darkened statuses)

| Token | Hex | Contrast (canvas / surface / raised) |
|---|---|---|
| bg-canvas | #f3f5f8 | n/a |
| bg-surface | #ffffff | n/a |
| bg-raised | #eaeef3 | n/a |
| text-1 | #1c2430 | 14.30 / 15.62 / 13.41 |
| text-2 | #4a5666 | 6.83 / 7.46 / 6.40 |
| text-3 | #5f6b7c | 4.95 / 5.41 / 4.64 |
| border | #c9d1dc | 1.41 / 1.54 (decorative) |
| border-strong | #7d8898 | 3.29 / 3.59 / 3.08 |
| accent | #0a7466 | 5.19 / 5.67 / 4.87; on-accent #ffffff = 5.67 |
| needs-you | #8a5a00 | 5.43 / 5.93 / 5.09 |
| failed | #c4262e | 5.25 / 5.73 / 4.92 |
| working | #0a5fc4 | 5.58 / 6.09 / 5.23 |
| ready | #17692b | 6.22 / 6.79 / 5.83 |
| asleep | #6d4fc4 | 5.39 / 5.89 / 5.05 |
| offline | #5f6b7c | 4.95 / 5.41 / 4.64 |

Light-theme note: the pastel dark accents do not survive inversion, so the light theme is a separate hand-darkened set. Reference light themes: Catppuccin Latte fails on 5 of 7 accents (section 1); One Light's green #50a14f and Solarized light's yellow would also fail.

Status design rule: accent (mint) and ready (green) are close in hue. Never rely on hue alone: every status carries a glyph and a text label (section 6, motif 15). WCAG 1.4.1 requires this anyway.

Non-text contrast: WCAG 1.4.11 requires 3:1 for control boundaries and meaningful graphics, with inactive controls and purely decorative graphics exempt [F: https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html]. Hence two border tokens: a quiet decorative `--border` for dividers (1.4-1.5:1, exempt) and `--border-strong` for inputs/buttons/focusable edges (>=3:1).

---

## 3. Monospace fonts

Google Fonts availability was verified by calling `https://fonts.googleapis.com/css2?family=...` and checking the HTTP status [F, this session]: 200 for JetBrains Mono, Geist Mono, Geist, IBM Plex Mono, Fira Code, Space Mono, Red Hat Mono, Martian Mono, Spline Sans Mono, DM Mono, Inter; 400 (not available) for Commit Mono, Iosevka, Maple Mono, Berkeley Mono.

| Font | Licence | Google Fonts | Ligatures | Tabular digits | 11-13px notes |
|---|---|---|---|---|---|
| JetBrains Mono | OFL-1.1, free commercial, no attribution needed [F: github.com/JetBrains/JetBrainsMono] | yes, variable wght 100-800 [F] | Yes, on by default via calt; `JetBrains Mono NL` has none [F]. ss01-20, cv01-99 sets [F] | Monospace = fixed advance, so digits are inherently tabular [B]; no tnum feature needed | "Height of lowercase is maximized" for small sizes [F]. Best small-size legibility in the set [B]. |
| Geist Mono | OFL-1.1 [F: github.com/vercel/geist-font] | yes [F] (variable wght 100-900) | calt ligatures in some builds [B]; use `font-variant-ligatures: none` if unwanted | inherently fixed [B] | Clean, slightly wider and lighter; very good pair with Geist sans [B]. |
| IBM Plex Mono | OFL-1.1 [F: github.com/IBM/plex] | yes, static 400/500/600 [F] | None [B] | fixed | Warm, slab-ish, "engineering" feel; slightly wide, fine at 12-13px [B]. |
| Fira Code | OFL-1.1 [F] | yes, variable wght 300-700 [F] | Many ligatures + arrows via calt; has `zero` and calt features [F] | fixed | Good, but ligatures on in UI text can read as quirky; disable for data. |
| Space Mono | OFL (Colophon for Google Fonts) [S] | yes, 400/700 only [F] | none [B] | fixed | Quirky geometric display face; weak at 11-12px; headings/brand only [B]. |
| Commit Mono | OFL-1.1, web use allowed [F: commitmono.com] | NO [F] (self-host; variable woff2 in "design" download) | calt ligatures, off by default [F] | fixed | Neutral; recommends weight 400 dark / 450 light [F]. |
| Iosevka | OFL-1.1 [F: github.com/be5invis/Iosevka] | NO [F] (self-host / custom build) | calt, partial; dlig [F] | fixed | Narrow, lets more columns fit; thin strokes hurt at 11px unless weight >=450 [B]. |
| Maple Mono | OFL-1.1 [F: github.com/subframe7536/maple-font] | NO [F]; on Fontsource [F] | smart ligatures via calt [F] | fixed | Rounded, playful, Nerd Font variant built-in [F]; less "pro". |
| Berkeley Mono | Paid commercial licence from US Graphics (page returned 403; could not fetch terms) [B] | NO [F] | yes, via features [B] | fixed | Very good aesthetically; licensing cost and self-hosting; not recommended for a shared repo without a licence decision. |

Recommendation: JetBrains Mono (mono UI) + Geist (sans prose). Both on Google Fonts, both OFL, both variable. One URL (verified 200, returns Geist 400-600 and JetBrains Mono 400-700):

```html
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Geist:wght@400..600&family=JetBrains+Mono:wght@400..700&display=swap" rel="stylesheet">
```

Fallback stacks
```css
--font-mono: "JetBrains Mono", ui-monospace, "SF Mono", SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace;
--font-sans: "Geist", ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
```
Fallback caveat: Menlo/SF Mono have different metrics; add `size-adjust` only if layout shift matters; use `font-display: swap` and keep layouts column-based (ch units) with slack.

Ligatures: JetBrains Mono ligatures are on by default. In a dashboard with IDs, hashes, paths and `-->`, turn them off for data and keep them for code blocks only: `font-variant-ligatures: none; font-feature-settings: "calt" 0;`. Do not rely on `tnum` for mono; for Geist sans use `font-variant-numeric: tabular-nums` where numbers align in columns [B].

Size / weight / line-height scale for mono UI (JetBrains Mono, 1ch = 0.6em):

| Token | Size | Weight | Line-height | Letter-spacing | Use |
|---|---|---|---|---|---|
| --fs-micro | 11px | 500 | 16px | 0.04em uppercase | kbd chips, status-bar segments, badge labels (never body) |
| --fs-label | 12px | 500 | 16px | 0.02em | labels, nav items, table headers, meta |
| --fs-data | 13px | 400 | 20px | 0 | table cells, logs, IDs, code (default mono UI size) |
| --fs-body-mono | 14px | 400 | 22px | 0 | inputs, dense paragraphs set in mono |
| --fs-h3 | 14px | 600 | 20px | 0 | `### ` subsection |
| --fs-h2 | 16px | 600 | 24px | -0.01em | `## ` section headers |
| --fs-h1 | 20px | 600 | 28px | -0.02em | page title |
| --fs-prose (Geist) | 15px | 400 | 24px (1.6) | 0 | paragraphs, help text |

Guidance: floor of 11px only for uppercase tracked labels; 12px minimum for lowercase; keep weight 400 on dark for body but use 500 for 11-12px labels because light-on-dark strokes bloom thin [B]. The ui-ux-pro-max entry advises "bold ruins mono character", 400 weight and 1.2x line-height for density [F, tool output]; I deviate on line-height: 1.2x is too tight for scanning tables, so use 1.4-1.6.

---

## 4. Mono vs sans pairing strategy

Set in mono: anything machine-shaped or scan-aligned: nav items, breadcrumbs, labels/eyebrows, table headers and cells, IDs, hashes, paths, timestamps, durations, counters, status text, badges, kbd chips, buttons (short imperative verbs), form field labels, code, section headers (`## `), toasts of the form `ok  saved 12 files`.
Set in sans (Geist): human prose of 2+ lines: descriptions, empty states, help text, onboarding copy, error explanations, long card bodies, comments/chat messages.
Rule of thumb: if it is a noun/verb the user could copy-paste into a terminal or compare column-to-column, mono; if it is a sentence to be read, sans. Never mix within one line except an inline `<code>` span inside prose.
Headline: mono for the page H1 and section headers gives the identity at ~10% of the surface; sans body keeps reading comfortable. The ui-ux-pro-max "Terminal CLI Monospace" pairing (single JetBrains Mono everywhere, 12/14/16 only) [F, tool output] gives maximum hacker feel but costs prose legibility; I recommend the hybrid instead. Its "Cyberpunk Mobile" pairing (Orbitron + JetBrains Mono) is too costume-like for a professional product (critique in section 9).

---

## 5. Icons

| Style | Notes | Verdict |
|---|---|---|
| Lucide | ISC licence [F: lucide.dev/license]; 24px grid, 2px stroke by default [B]; inline SVG, tree-shakeable | Primary icon set. Set `stroke-width: 1.5` at 16px for crispness with mono text. |
| Phosphor | Six weights (thin to duotone) [B]; ui-ux-pro-max recommends Phosphor `Terminal` icon for console [F, tool output] | Good alternative if weight variation is wanted; I could not verify its licence this session (fetch returned nothing). |
| Nerd Font glyphs (powerline, devicons) | Require patched fonts, private-use codepoints; Maple Mono ships NF built-in [F] | Avoid on the web: tofu boxes when font fails, screen readers read garbage. Reproduce powerline separators with CSS clip-path instead. |
| Unicode box-drawing, geometric, braille | Native in JetBrains Mono (box drawing and braille are covered; Maple states coverage explicitly [F], JetBrains assumed [B]) | Use for tiny status glyphs (`● ○ ▲ ✕ ◐ ▸ ├─ └─`), borders and spinners. Give each `aria-hidden="true"` and put the meaning in text. |
| Braille spinners | cli-spinners `dots`: frames ⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ at 80ms; `dots2`: ⣾⣽⣻⢿⡿⣟⣯⣷ at 80ms [F: github.com/sindresorhus/cli-spinners] | Use for `working`. Slow to 100-120ms in UI. |

Rule: one icon family (Lucide) for actions, plus unicode glyphs for state and decoration. Never emoji.

---

## 6. Fifteen motifs, copy-pasteable CSS

Assume the tokens in section 8 are loaded.

**1. Prompt glyph**
```css
.prompt::before{content:"$ ";color:var(--accent);font-weight:600;user-select:none}
.prompt.root::before{content:"# ";color:var(--status-needs-you)}
```
```html
<span class="prompt">pal status --watch</span>
```

**2. Blinking caret** (reduced-motion safe, see section 7)
```css
.caret::after{content:"";display:inline-block;width:.6ch;height:1.15em;margin-left:2px;vertical-align:text-bottom;background:var(--accent);animation:caret-blink 1.1s steps(1,end) infinite}
@keyframes caret-blink{50%{opacity:0}}
@media (prefers-reduced-motion:reduce){.caret::after{animation:none}}
```

**3. Section headers `## `**
```css
.h2{font:600 var(--fs-h2)/24px var(--font-mono);color:var(--text-1);margin:0 0 var(--s-3)}
.h2::before{content:"## ";color:var(--accent);font-weight:400}
.h3::before{content:"### ";color:var(--text-3);font-weight:400}
```

**4. Breadcrumbs with `/`**
```css
.crumbs{display:flex;flex-wrap:wrap;gap:0;font:500 var(--fs-label)/16px var(--font-mono);color:var(--text-2)}
.crumbs a{color:var(--text-2);text-decoration:none}
.crumbs a:hover{color:var(--accent);text-decoration:underline}
.crumbs a+a::before,.crumbs a+span::before{content:"/";margin:0 .6ch;color:var(--text-3)}
.crumbs [aria-current]{color:var(--text-1)}
```

**5. Dashed separators**
```css
.hr{border:0;border-top:1px dashed var(--border-strong);margin:var(--s-4) 0}
.hr-label{display:flex;align-items:center;gap:1ch;color:var(--text-3);font:500 var(--fs-micro)/16px var(--font-mono);text-transform:uppercase;letter-spacing:.06em}
.hr-label::after{content:"";flex:1;border-top:1px dashed var(--border)}
```

**6. Box-drawing / corner-bracket border** (pure CSS, no ASCII text to read aloud)
```css
.box{position:relative;padding:var(--s-4);background:var(--bg-surface);border:1px solid var(--border)}
.box::before,.box::after{content:"";position:absolute;width:8px;height:8px;border:1px solid var(--accent);pointer-events:none}
.box::before{top:-1px;left:-1px;border-right:0;border-bottom:0}
.box::after{bottom:-1px;right:-1px;border-left:0;border-top:0}
.box[data-title]::marker{content:none}
```
Titled-border variant (legend-style `┌─ title ─┐`):
```css
fieldset.box{border:1px solid var(--border-strong);margin:0}
fieldset.box>legend{padding:0 1ch;font:500 var(--fs-label)/16px var(--font-mono);color:var(--text-2)}
```

**7. kbd chips**
```css
kbd{display:inline-block;min-width:1.8em;padding:1px 6px;text-align:center;font:500 var(--fs-micro)/16px var(--font-mono);color:var(--text-2);background:var(--bg-raised);border:1px solid var(--border-strong);border-bottom-width:2px;border-radius:4px}
```

**8. Inverse-video selection and active row**
```css
::selection{background:var(--accent);color:var(--on-accent)}
.row[aria-selected="true"]{background:var(--accent);color:var(--on-accent)}
.row[aria-selected="true"] *{color:inherit}
```
Measured: #0c0f13 on #5eead4 = 12.98:1 (dark); #fff on #0a7466 = 5.67:1 (light).

**9. Status-bar segments (powerline-style, no Nerd Font)**
```css
.statusbar{display:flex;align-items:stretch;height:24px;font:500 var(--fs-micro)/24px var(--font-mono);background:var(--bg-raised);color:var(--text-2);border-top:1px solid var(--border)}
.seg{padding:0 12px;position:relative;white-space:nowrap}
.seg.mode{background:var(--accent);color:var(--on-accent);font-weight:600;padding-right:16px;clip-path:polygon(0 0,calc(100% - 8px) 0,100% 50%,calc(100% - 8px) 100%,0 100%)}
.seg+.seg:not(.mode){border-left:1px solid var(--border)}
.seg.right{margin-left:auto}
```

**10. Diff-stat bars**
```css
.diffstat{display:inline-flex;gap:1px;vertical-align:middle}
.diffstat i{width:6px;height:10px;background:var(--border-strong)}
.diffstat i.add{background:var(--status-ready)}
.diffstat i.del{background:var(--status-failed)}
.diffstat-num .add{color:var(--status-ready)}.diffstat-num .del{color:var(--status-failed)}
```
```html
<span class="diffstat-num"><span class="add">+42</span> <span class="del">-7</span></span>
<span class="diffstat" aria-hidden="true"><i class="add"></i><i class="add"></i><i class="add"></i><i class="del"></i><i></i></span>
```
Always print the numbers; the bars are decoration (colour-only otherwise).

**11. Braille spinner (CSS only, no JS)**
```css
.spin{display:inline-block;width:1ch;height:1.4em;overflow:hidden;vertical-align:bottom;line-height:1.4em;color:var(--status-working)}
.spin>span{display:block;white-space:pre;animation:spin-steps .9s steps(10) infinite}
@keyframes spin-steps{to{transform:translateY(-14em)}}
@media (prefers-reduced-motion:reduce){.spin>span{animation:none}}
```
Height is 1.4em per frame, 10 frames, so translate is -14em. Markup, frames separated by newlines:
```html
<span class="spin" role="img" aria-label="working"><span>⠋
⠙
⠹
⠸
⠼
⠴
⠦
⠧
⠇
⠏</span></span>
```
Reduced motion shows the first frame, a static dot cluster. Frames from cli-spinners `dots` [F].

**12. Glow (subtle, one use per view)**
```css
.glow{text-shadow:0 0 8px color-mix(in srgb,var(--accent) 45%,transparent)}
.btn-primary:focus-visible,.card[data-live]{box-shadow:0 0 0 1px var(--accent),0 0 16px -2px color-mix(in srgb,var(--accent) 35%,transparent)}
```
Never put glow on body text or on status dots in lists; it smears small text.

**13. Scanline / CRT (hero or empty states only)**
```css
.crt{position:relative;isolation:isolate}
.crt::after{content:"";position:absolute;inset:0;pointer-events:none;z-index:1;
 background:repeating-linear-gradient(to bottom,rgb(0 0 0/.12) 0 1px,transparent 1px 3px);mix-blend-mode:multiply;opacity:.6}
[data-theme="light"] .crt::after{display:none}
```
Measured: a 4-8% black scanline overlay moves text-3 contrast on surface only from 5.06 to 5.10-5.14 (negligible, because mean luminance barely changes). Real risk is perceptual: fine stripes at 1-3px cause moiré on zoom and shimmer on scroll. Apply only to non-reading areas.

**14. Noise / grain (static, tasteful)**
```css
body::before{content:"";position:fixed;inset:0;pointer-events:none;z-index:0;opacity:.035;
 background-image:url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='120' height='120'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2' stitchTiles='stitch'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>")}
[data-theme="light"] body::before{opacity:.02}
```
Static only, no animated grain. Keep it behind content (z-index 0, content at z-index 1+).

**15. Status badge: glyph + label + colour (the six statuses)**
```css
.status{display:inline-flex;align-items:center;gap:.7ch;font:500 var(--fs-label)/16px var(--font-mono);color:var(--c)}
.status::before{content:var(--g);width:1ch;text-align:center}
.status[data-s="needs-you"]{--c:var(--status-needs-you);--g:"▲"}
.status[data-s="failed"]{--c:var(--status-failed);--g:"✕"}
.status[data-s="working"]{--c:var(--status-working);--g:"◐"}
.status[data-s="ready"]{--c:var(--status-ready);--g:"●"}
.status[data-s="asleep"]{--c:var(--status-asleep);--g:"☾"}
.status[data-s="offline"]{--c:var(--status-offline);--g:"○"}
```
For `working` replace the `::before` with the braille spinner (motif 11). Shapes differ (triangle, cross, half, solid, crescent, hollow) so colour is never the only signal. `☾` may render as emoji in some fonts; if so use `z` or `◑` instead.

Extra motifs (not counted): tree lines `├─ └─ │` in `<pre>`, `[ ok ]` / `[fail]` bracketed tags, `...` ellipsis loading text, `--flag` styled chips.

---

## 7. Motion rules (reduced-motion safe)

Principle: all decorative motion is opt-out via `prefers-reduced-motion`; no information is carried by motion alone [aligned with ui-ux-pro-max accessibility checklist: "reduced-motion" required for the cyberpunk style, tool output [F]].

```css
:root{--dur-fast:120ms;--dur-med:200ms;--ease:cubic-bezier(.2,.7,.2,1)}
@media (prefers-reduced-motion:reduce){
  *,*::before,*::after{animation-duration:.001ms!important;animation-iteration-count:1!important;transition-duration:.001ms!important;scroll-behavior:auto!important}
  .caret::after{animation:none;opacity:1}
  .spin>span{animation:none}
  .pulse{animation:none}
}
```
- Caret: 1.1s `steps(1,end)` hard on/off (not a fade), only on the single focused input or the terminal line, never on every field. Reduced motion: solid, not blinking. Stop after 10s of inactivity if it persists (WCAG 2.2.2 pause/stop/hide applies to anything auto-moving >5s) [B].
- Spinner: 80-120ms per frame `steps(10)`. Reduced motion: static first frame plus the text label `working` (the label is always present).
- Pulse (live/working dot): opacity 1 to .45 over 1.6s ease-in-out; max 3 pulsing items per screen; reduced motion: no animation, keep the glyph.
```css
.pulse{animation:pulse 1.6s ease-in-out infinite}
@keyframes pulse{50%{opacity:.45}}
```
- State changes (hover, focus): 120-200ms colour/opacity transitions only; animate `transform`/`opacity`, never width/height.
- No flashing >3 times/second (WCAG 2.3.1); no glitch/jitter effects on text.

---

## 8. Recommended theme: `dev-native` (all custom properties)

Dark is default (`:root`). Light via `data-theme="light"`; `data-theme="auto"` follows the OS. Paste into a stylesheet and link the Google Fonts tag from section 3.

```css
:root{
  color-scheme:dark;

  /* surfaces */
  --bg-canvas:#0c0f13;
  --bg-surface:#12161c;
  --bg-raised:#1a2029;
  --bg-overlay:rgb(5 7 10/.72);

  /* text */
  --text-1:#dde4ee;   /* 15.0 / 14.2 / 12.8 on canvas/surface/raised */
  --text-2:#a0abbc;   /*  8.3 /  7.8 /  7.1 */
  --text-3:#7c889b;   /*  5.4 /  5.1 /  4.6 */

  /* lines */
  --border:#2a3342;          /* decorative dividers, 1.4-1.5:1, exempt */
  --border-strong:#65738a;   /* control edges, 4.0 / 3.8 / 3.4 */

  /* brand */
  --accent:#5eead4;          /* 13.0 / 12.3 / 11.1 */
  --accent-dim:#1c3b3a;      /* tinted fill for active nav/selection hint */
  --on-accent:#0c0f13;       /* 13.0:1 on accent */
  --focus-ring:#5eead4;

  /* status (always pair with glyph + label) */
  --status-needs-you:#f5b94a; /* 10.9 / 10.3 / 9.3 */
  --status-failed:#ff6b78;    /*  7.0 /  6.6 / 6.0 */
  --status-working:#6cb2ff;   /*  8.6 /  8.2 / 7.4 */
  --status-ready:#7ee08a;     /* 11.8 / 11.2 / 10.1 */
  --status-asleep:#a99aee;    /*  7.8 /  7.4 / 6.7 */
  --status-offline:#7c889b;   /*  5.4 /  5.1 / 4.6 */

  /* type */
  --font-mono:"JetBrains Mono",ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,"Liberation Mono",monospace;
  --font-sans:"Geist",ui-sans-serif,system-ui,-apple-system,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif;
  --fs-micro:11px;--fs-label:12px;--fs-data:13px;--fs-body-mono:14px;--fs-h3:14px;--fs-h2:16px;--fs-h1:20px;--fs-prose:15px;
  --lh-tight:16px;--lh-data:20px;--lh-prose:1.6;
  --fw-regular:400;--fw-medium:500;--fw-semibold:600;

  /* space (4px base), radius, motion */
  --s-1:4px;--s-2:8px;--s-3:12px;--s-4:16px;--s-5:24px;--s-6:32px;--s-7:48px;
  --r-sm:3px;--r-md:6px;--r-lg:8px;   /* small radii: terminal-ish but not brutalist */
  --dur-fast:120ms;--dur-med:200ms;--ease:cubic-bezier(.2,.7,.2,1);
  --shadow-pop:0 8px 24px rgb(0 0 0/.45);
  --glow:0 0 16px -2px color-mix(in srgb,var(--accent) 35%,transparent);
}

:root[data-theme="light"]{
  color-scheme:light;
  --bg-canvas:#f3f5f8;--bg-surface:#ffffff;--bg-raised:#eaeef3;--bg-overlay:rgb(20 28 40/.45);
  --text-1:#1c2430;--text-2:#4a5666;--text-3:#5f6b7c;
  --border:#c9d1dc;--border-strong:#7d8898;
  --accent:#0a7466;--accent-dim:#d5ece8;--on-accent:#ffffff;--focus-ring:#0a7466;
  --status-needs-you:#8a5a00;--status-failed:#c4262e;--status-working:#0a5fc4;
  --status-ready:#17692b;--status-asleep:#6d4fc4;--status-offline:#5f6b7c;
  --shadow-pop:0 8px 24px rgb(20 28 40/.15);
  --glow:none;
}

@media (prefers-color-scheme:light){
  :root[data-theme="auto"]{
    color-scheme:light;
    --bg-canvas:#f3f5f8;--bg-surface:#ffffff;--bg-raised:#eaeef3;--bg-overlay:rgb(20 28 40/.45);
    --text-1:#1c2430;--text-2:#4a5666;--text-3:#5f6b7c;
    --border:#c9d1dc;--border-strong:#7d8898;
    --accent:#0a7466;--accent-dim:#d5ece8;--on-accent:#ffffff;--focus-ring:#0a7466;
    --status-needs-you:#8a5a00;--status-failed:#c4262e;--status-working:#0a5fc4;
    --status-ready:#17692b;--status-asleep:#6d4fc4;--status-offline:#5f6b7c;
    --shadow-pop:0 8px 24px rgb(20 28 40/.15);--glow:none;
  }
}

/* base */
html{background:var(--bg-canvas);color:var(--text-1)}
body{margin:0;font:var(--fw-regular) var(--fs-data)/var(--lh-data) var(--font-mono);
  font-variant-ligatures:none;-webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility}
p,.prose{font:var(--fw-regular) var(--fs-prose)/var(--lh-prose) var(--font-sans);color:var(--text-2);max-width:68ch}
a{color:var(--accent);text-underline-offset:3px}
:focus-visible{outline:2px solid var(--focus-ring);outline-offset:2px;border-radius:var(--r-sm)}
.card{background:var(--bg-surface);border:1px solid var(--border);border-radius:var(--r-md)}
.raised{background:var(--bg-raised)}
input,select,textarea,button{font:inherit;color:var(--text-1);background:var(--bg-surface);border:1px solid var(--border-strong);border-radius:var(--r-sm)}
button.primary{background:var(--accent);color:var(--on-accent);border-color:var(--accent);font-weight:600}
.muted{color:var(--text-3)}
```

Tokens-in-use check: text-3 (5.06:1 on surface) is the lowest allowed text; do not set it on `--bg-raised` in light-weight 11px copy without noting 4.56:1 margin.

Theme-switching snippet (no framework):
```html
<script>
try{var t=localStorage.getItem("theme");if(t)document.documentElement.dataset.theme=t}catch(e){}
</script>
```
Place in `<head>` before CSS paints to avoid flash; wrap storage in try/catch.

---

## 9. Critique of ui-ux-pro-max output and do / don't

ui-ux-pro-max findings (search.py; the `motion` domain does not exist, valid domains are style, color, chart, landing, product, ux, typography, icons, gsap, react, web, google-fonts [F, tool error output]):
- typography "monospace developer"/"terminal": returns "Terminal CLI Monospace" (JetBrains Mono only, 12/14/16 strict, weight 400 only, line-height 1.2x), "Brutalist Raw" (Space Mono) and "Pixel Retro" (Press Start 2P + VT323) for "retro terminal". Useful for font choice; I reject 1.2x line-height and "no in-between sizes" for dense data UIs, and Space Mono/pixel fonts for body.
- color: "Developer Tool / IDE" gives bg #0F172A, accent #22C55E, border #475569, muted fg #94A3B8; "Autonomous Drone Fleet Manager" gives #00FF41 on #0D1117 with #FF3333 alert. The #00FF41 pure matrix green is a gimmick: it reads as hacker costume and #FF3333 is only about 5.3:1 on #0D1117 but has chroma/vibration issues beside green. "cyberpunk hacker" returned 0 colour rows.
- style "cyberpunk-ui": neon #00FF00/#FF00FF/#00FFFF on #0D0D0D, glitch animation, scanlines; the entry itself marks light mode "not-recommended" and lists required contrast-text-4.5, visible-focus, reduced-motion [F, tool output]. Conclusion: borrow the terminal grammar and a single restrained scanline, drop the glitch and neon.
- icons: the DB's `terminal` entry is Phosphor; no match for "monospace developer" or "cyberpunk hacker" [F]. I chose Lucide plus unicode glyphs; verify Phosphor licence before switching.

Do
- Make hierarchy with lightness steps of one hue (canvas/surface/raised), not with borders everywhere.
- Keep mono for machine-shaped data; sans for prose.
- One accent (mint) plus six semantic statuses; each status has glyph + label.
- Lift muted/comment colours until >=4.5:1 for text, >=3:1 for control borders.
- Use real hit areas: 32px min row height on desktop, 44px on touch, regardless of the 12-13px type.
- Use `ch` units for column widths, `font-variant-ligatures:none` for data, `tabular-nums` on any sans numerals.
- Keep decorative effects to 1-2 per screen (caret and a corner-bracket frame are enough).
- Test every theme swap with the contrast script before shipping new palettes.

Don't
- Don't use a theme's "comment" colour as secondary text (1.7-4.0:1 in 13 of 16 themes surveyed).
- Don't use pure #000 canvas with #fff text (halation); use #0c0f13 / #dde4ee.
- Don't use #00FF41/#00FFFF neon as body or status text; reserve saturated green for nothing.
- Don't convey status by hue alone; mint accent vs green ready is already close.
- Don't blink anything except the caret, and never past reduced-motion.
- Don't use Nerd Font glyphs, emoji or ASCII art that screen readers will read aloud; mark decorative glyphs `aria-hidden`.
- Don't set long prose in mono, and don't set all caps tracked labels longer than 3 words.
- Don't ship scanlines over reading areas or animated grain.
- Don't mix more than two families (JetBrains Mono + Geist).

---

## 10. Sources

Fetched [F]
- Catppuccin palette: https://catppuccin.com/palette/
- Tokyo Night: https://raw.githubusercontent.com/folke/tokyonight.nvim/main/extras/lua/tokyonight_night.lua
- Dracula: https://draculatheme.com/spec
- Nord: https://www.nordtheme.com/docs/colors-and-palettes
- Gruvbox: https://raw.githubusercontent.com/morhetz/gruvbox/master/colors/gruvbox.vim
- Kanagawa: https://raw.githubusercontent.com/rebelot/kanagawa.nvim/master/lua/kanagawa/colors.lua
- Everforest: https://raw.githubusercontent.com/sainnhe/everforest/master/autoload/everforest.vim
- Solarized: https://ethanschoonover.com/solarized/
- Rose Pine / GitHub / One Dark / Zenburn / Vesper / Ayu via chromata ports: https://docs.rs/crate/chromata/1.0.0/source/src/popular/rose_pine.rs , .../github.rs , .../one_dark.rs , .../zenburn.rs , .../vesper.rs , .../ayu.rs (Rose Pine official site pages listed role names but no hex values)
- Fonts: https://github.com/JetBrains/JetBrainsMono , https://github.com/vercel/geist-font , https://github.com/tonsky/FiraCode , https://github.com/IBM/plex , https://commitmono.com/ , https://github.com/be5invis/Iosevka , https://github.com/subframe7536/maple-font
- Google Fonts CSS2 API syntax: https://developers.google.com/fonts/docs/css2 ; availability checked by direct requests to https://fonts.googleapis.com/css2
- Lucide licence: https://lucide.dev/license
- Braille spinners: https://raw.githubusercontent.com/sindresorhus/cli-spinners/main/spinners.json
- WCAG 1.4.11: https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html

Snippet only [S]
- Vesper #101010 bg confirmed via ports; #FFC799/#99FFE4 accents not confirmed on the official repo (https://github.com/raunofreiberg/vesper); Ayu foreground discrepancy (#CBCCC6 vs #CCCAC2)
- Space Mono described as Colophon for Google Fonts

Not fetched / [B]
- Berkeley Mono pricing and licence (usgraphics.com returned 403)
- Phosphor licence and icon count (page returned no values)
- JetBrains Mono zero glyph and tnum behaviour; Lucide 2px/24px defaults; Geist sans tnum support; Menlo/SF Mono metric differences
- Powerline segment shape, kbd styling, and grain/scanline taste judgments are my own design opinion

Contrast scripts: /private/tmp/claude-501/-Users-0x1-Documents-agentics/cd9addf4-1c1b-499f-a66f-29784de46533/scratchpad/cr.py , pal.py , fix.py
