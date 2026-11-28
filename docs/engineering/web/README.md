# Web UI

The website a person uses: one React single-page app in `web/`, built to `web/dist/` and embedded
in the `muster` binary (ADR-012). The broker serves it on 127.0.0.1 next to the API. The macOS app
shows the same website in its window (see [`../app/README.md`](../app/README.md)).

The browser API itself is in [`../contract.md`](../contract.md). This file covers how the UI uses it.

## Stack

From `web/package.json` (exact versions from `web/pnpm-lock.yaml`):

| Part | Package | Version |
|---|---|---|
| UI | `react`, `react-dom` | 19.3.1 |
| Routing | `@tanstack/react-router` | 1.170.46 |
| Server state | `@tanstack/react-query` | 5.108.4 |
| Terminal | `@xterm/xterm` | 6.0.0 |
| Build | `vite`, `@vitejs/plugin-react` | 8.4.0, 6.3.0 |
| Types | `typescript` | 7.0.2 |
| Unit tests | `vitest` | 5.1.2 |
| End-to-end | `@playwright/test` | 1.65.1 |
| Package manager | `pnpm` | 10.34.5 (`packageManager`) |

No CSS framework and no graph library. The graph is hand-written SVG (`web/src/ui/Graph.tsx`).

## Build and embed

- `pnpm --dir web build` runs `tsc --noEmit`, then `vite build` into `web/dist/`.
  `dist/` is in `web/.gitignore`.
- `crates/broker/src/web.rs` embeds `web/dist/` with `rust-embed` at compile time
  (`#[allow_missing = true]`, so the Rust build works without it).
- A request for a known file gets that file with its MIME type. Any other path outside `/api`
  gets `index.html`, so the router handles deep links such as `/tasks/t-101`.
- An unknown `/api/...` path gets a JSON 404 (`ApiError`), never `index.html`.
- If the binary was built without `dist/`, every page is a short HTML note that says to run
  `pnpm --dir web build` and rebuild.
- `cargo xtask build` runs `pnpm install --frozen-lockfile`, `pnpm build`, then
  `cargo build --release -p muster`, so the embed is never stale (`xtask/src/main.rs`).

## Routes and screens

Routes are in `web/src/router.tsx`. Every route sits under `Root` (`web/src/ui/Shell.tsx`).

| Route | File | What it shows | Spec screen |
|---|---|---|---|
| any, signed out | `ui/Landing.tsx` | Landing with Continue with GitHub (`/api/auth/github`) | S-01 |
| `/` | `ui/Home.tsx` | Summary line, pairing cards, the graph, tasks grouped as Needs you, Working, Ready for review, Done, Stopped; the communicator chat on the right (`ui/Chat.tsx`). With no workers and no tasks: the empty state with the worker command | S-04 |
| `/tasks/$taskId` | `ui/Home.tsx`, `ui/Task.tsx` | Home with the task in the side panel instead of the chat. Tabs: Conversation, Screen, Changes, Details. Banners for failed, stopped and paused; Retry, Start it again, Pause, Resume, Stop, a note to the agent | S-06 |
| `/workers` | `ui/Workers.tsx` | One card per worker: state, folder, scope, role, its tasks, last seen | S-08 |
| `/workers/add` | `ui/AddWorker.tsx` | The `muster worker` command for a folder, then the code to confirm, then paired | S-02 |
| `/workers/$workerId` | `ui/Workers.tsx` | Overview (state, folder, login in effect, key, sessions, context, tasks) and Settings (role, context, where agents sign in) | S-09 |
| `/settings` | `ui/Settings.tsx` | Connections (GitHub, the Claude login for workers, workers), Audit log, Account (theme) | S-10 |

The shell also draws the side bar (Home, Workers, Settings, with a Needs you badge), a status
bar (live connection, repository, workers online, tasks working) and the command palette.

Not built: S-03, S-05 (tasks live on Home), the Files tab of S-06, S-07, S-11, S-12, and the
S-09 remote access and activity screens.

## Data flow

1. `Root` reads `/api/me` (`useMe` in `web/src/api.ts`). Signed out shows Landing.
2. Signed in, `App` reads `/api/snapshot` once (`useSnapshot`). The query client in
   `web/src/main.tsx` uses `staleTime: Infinity` and no refetch on focus: the stream keeps it fresh.
3. `useLive` in `web/src/live.ts` opens one `EventSource` on `/api/live`. Each message is a `Live`
   event (`web/src/gen/Live.ts`):

| Event `type` | Where it goes |
|---|---|
| `worker`, `pairing`, `task`, `session`, `approval`, `plan`, `message` | upserted by id into the `["snapshot"]` cache (`applyLive`) |
| `worker_gone`, `pairing_gone` | removed from the snapshot |
| `step` | appended to `["steps", session]`, last 500 kept (`appendStep`) |
| `audit` | appended to `["audit"]` once per `seq` (`appendAudit`) |
| `vault` | replaces `["vault"]` |

- A step or audit event only updates a list that is already in the cache.
- On every `open` (first connect and each reconnect) the snapshot query is invalidated and read
  again, because events sent while away are lost. The broker ends the stream when a client lags.
- The status bar shows the stream state: connecting, connected or reconnecting.
- Every action is a `POST` or `PUT` through `api` in `web/src/api.ts`, which adds `x-muster: 1`
  to every non-GET and turns an `ApiError` body into the thrown message.
- `useAct` (`web/src/ui/common.tsx`) wraps an action as a mutation and shows its error as a toast.
- `useApply` folds the response (a `Task`, `Plan`, `Session`...) into the snapshot the same way a
  live event would, so the screen changes before the event arrives.
- The Details tab reads `/api/audit?task=<id>` under the key `["audit", id]` and polls it every
  5 s; live audit events do not reach that key.

## Session screen

`web/src/ui/Screen.tsx`, on the task's Screen tab:
- An xterm `Terminal` (120 by 32, the `--f-mono` font, colors from `--term-bg` and `--term-fg`).
- A WebSocket to `/api/sessions/{id}/screen`. Bytes from the broker are written to the terminal:
  a snapshot first, then changes.
- Keys are sent only while `session.controlled` is true. Otherwise the terminal has
  `disableStdin` and nothing is sent.
- Take control opens a confirmation, then posts `{ take: true }` to `/api/sessions/{id}/control`.
  Give back posts `{ take: false }`. The broker audits both.
- When the socket closes, the card says so and offers Reconnect.
- On an asleep or offline worker the tab shows the state, not the screen.

## Status words and vocabulary

- `web/src/status.ts` holds the six status words from the spec: Needs you, Failed, Working, Ready,
  Asleep, Offline. `St` in `web/src/ui/common.tsx` always draws an icon with the word.
- `taskStatus` maps task states to those words. An active task on an asleep or offline worker
  shows the worker's state. A paused task reads Asleep, and `taskDetail` tells "paused by you"
  from "paused, will resume". Merged reads Ready with the detail "merged".
- `forgeName` and `openPullRequestLabel` say GitHub only when the forge is GitHub.
- Words a person sees follow the spec's Vocabulary: worker, task, pull request, communicator.
  The end-to-end run fails a checked page that shows any word the Vocabulary replaces
  (`FORBIDDEN` in `web/e2e/owner.e2e.ts`).

## Command palette and @mention

- Cmd or Ctrl and K toggles the palette (`web/src/ui/Palette.tsx`). Items come from
  `paletteItems` in `web/src/palette.ts`: go to Home, Workers or Settings; ask the communicator;
  add a worker; switch theme; open any task or worker. The filter matches group and label,
  ignoring case, at most 10 items. Arrows move, Enter runs, Esc closes.
- `g` then `h`, `m` or `s` goes to Home, Workers or Settings within 1.5 s (`useGoKeys` in
  `web/src/ui/Shell.tsx`). It is ignored while typing in a field or the terminal.
- In the ask bar (`web/src/ui/Chat.tsx`), `@` opens a list from `web/src/mention.ts`: workers
  and the live non-communicator sessions (by task id), each with its state word, at most six.
  Tab completes, arrows move, Esc closes, Enter sends.
- Sending posts `{ text }` to `/api/say`. The broker routes `@name text` to that worker or
  session; anything else goes to the communicator. The task panel's note box sends `@<task> text`.

## Design tokens

- `web/src/styles.css` starts with the tokens copied from `docs/product/prototype/tokens.tpl.css`:
  surfaces (`--bg-*`), text (`--text-*`), borders, `--accent`, one color, background and text per
  status (`--st-needs`, `--st-failed`, `--st-working`, `--st-ready`, `--st-asleep`, `--st-offline`),
  terminal colors and shadows.
- Dark is the default. The `light` class on `<html>` switches. `setTheme` and `loadTheme` in
  `web/src/ui/Settings.tsx` keep the choice in `localStorage` under `muster-theme`.
- The font is `JetBrains Mono` with a `ui-monospace` fallback; no font file is shipped.

## Tests

`pnpm test` runs Vitest on the pure modules. 22 tests in four files, with shared builders in
`web/src/fixtures.ts`:

| File | Covers |
|---|---|
| `web/src/live.test.ts` | `applyLive` adds, replaces in place, removes, dedupes messages, ignores step and audit; `appendAudit` dedupes by `seq`; `appendStep` keeps 500 |
| `web/src/mention.test.ts` | the trailing `@` query, options (workers and sessions, never the communicator), prefix match ignoring case, the state word, completion and parsing |
| `web/src/palette.test.ts` | items for pages, actions, tasks and workers; the limit of 10; the filter |
| `web/src/status.test.ts` | pause detail, the login in effect, forge words, the vault line |

No component is rendered in a unit test. Screens are covered by the end-to-end run in
`web/e2e/` (Playwright, started by `cargo xtask e2e`; see [`../ci_cd/README.md`](../ci_cd/README.md)).

## Develop against a running broker

```sh
pnpm --dir web install
target/release/muster broker --fake-forge ~/some/test-repo   # in another tab
pnpm --dir web dev
```

`web/vite.config.ts` proxies `/api` (with WebSocket), `/worker` and `/git` to
`http://127.0.0.1:7777` with `changeOrigin`, because the broker answers only
`Host: 127.0.0.1:<port>`. Open the address Vite prints. `pnpm typecheck` runs `tsc` alone.

After a change to `crates/proto`, run `cargo test -p muster-proto` to regenerate `web/src/gen/`
(ts-rs, `TS_RS_EXPORT_DIR` in `.cargo/config.toml`). Never edit `web/src/gen/` by hand.

## Known limits

- The "Cannot reach the broker" message names port 7777 even when the broker runs on another one.
- The terminal has a fixed size of 120 by 32 and does not follow the panel width.
- Steps and the plain audit list load once and then grow from the stream; the task's audit lines
  poll every 5 s.
- `tsconfig.json` includes only `src` and `vite.config.ts`, so `web/e2e/` is not type-checked
  by `pnpm typecheck`.
- One person only; there is no sign-out.
