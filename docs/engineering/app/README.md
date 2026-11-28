# macOS app

`app/` is a Tauri 2 menu bar app that runs the `muster` binary and shows the broker's own website
in a window (ADR-027). It is a thin shell, not a second UI: the only page it owns is first-run
setup. Everything else the person sees is the website described in
[`../web/README.md`](../web/README.md).

## Files

| Path | What it is |
|---|---|
| `app/src/main.rs` | Tauri setup: the window, navigation rules, the three commands, the menu bar, signals, test modes |
| `app/src/supervisor.rs` | Starts, reuses and stops the `muster` child processes. No Tauri, so the smoke test drives the same code as the menu |
| `app/ui/` | The setup page (`index.html`, `setup.js`, `setup.css`), served from the binary |
| `app/capabilities/setup.json` | Which commands the window may call |
| `app/build.rs` | Declares the app's commands to `tauri-build` |
| `app/tauri.conf.json` | Product name, identifier `local.muster.app`, CSP, `frontendDist: ui`, bundling off |
| `app/tests/smoke.rs` | The smoke test |
| `app/icons/` | `icon.icns`, `icon.png` and the menu bar template `tray.png` |

## Its own Cargo workspace

`app/Cargo.toml` starts with an empty `[workspace]`, so it is not a member of the root workspace.
The root `cargo build`, `cargo test` and the Linux CI jobs never build Tauri. The app does not
link any Muster crate; it only runs the binary. It has its own `app/Cargo.lock` and repeats the
workspace lints (`unsafe_code` denied, `unwrap_used` and `expect_used` denied).

Dependencies: `tauri` 2.12 (`tray-icon`, `image-png`, `custom-protocol`), `tauri-build` 2.7,
`serde`, `serde_json`, `rustix` (process groups) and `tokio` (signals only).

## First launch

Settings live in `settings.json` in the app's config folder (`app_config_dir()`). With no file:

1. The window opens the setup page (`tauri://localhost/index.html`). `setup.js` polls the
   `status` command every 800 ms.
2. The person picks the **data folder**. The default is `~/Library/Application Support/Muster`.
   It holds the database, the audit log, the fake forge and `logs/`.
3. Optionally, a **worker folder** for one local worker. Without one, only the broker runs.
4. **Start Muster** calls `start`. The app saves the settings and starts in the background.
5. The supervisor runs `muster doctor --port <port> --data <data> [--folder <folder>]` and keeps
   its `fix:` lines. A `worker folder` line counts only when a folder was picked.
6. Any `fix:` line stops the start. The page shows them under "Fix these first", and Start can be
   pressed again.
7. Once the broker answers, `status` returns its port and the page goes to
   `http://127.0.0.1:<port>/`.

With a settings file, the app starts at once and shows the website when it is up.

The folder picker is `osascript` with `choose folder`, so no Tauri plugin is needed.

## The supervisor

`Supervisor::start` in `app/src/supervisor.rs`, in order:

1. If it already runs a broker, return its port.
2. Create the data folder.
3. **Reuse.** Open `<data>/broker.lock`. If another process holds the lock, read the port written
   in it and call `/api/health`. If that answers, use that broker and mark it as not ours.
4. **Port.** 7777 when it can bind it on 127.0.0.1 (the port terminal workers use by default),
   else any free port on 127.0.0.1.
5. **Doctor**, as above.
6. **Broker.** `muster broker --port <port> --data <data>`, plus `--github` when
   `<data>/github-app.json` exists (otherwise the broker's default, the fake forge), plus
   `--vault-key-file` in the test modes only. Output goes to `<data>/logs/broker.log`.
7. **Health.** Poll `GET /api/health` every 100 ms for up to 20 s. If the broker exits or the time
   runs out, stop it and show the last 5 lines of its log.
8. **Worker.** If a folder was picked:
   `muster worker --broker ws://127.0.0.1:<port>/worker --folder <folder>`, logged to
   `<data>/logs/worker.log`. If it cannot start, the broker is stopped too.

- Each child runs in its own process group (`process_group(0)`) with stdin closed.
- Its `PATH` is the login shell's `PATH` plus the usual Homebrew and system folders
  (`login_path`), because an app opened from Finder gets a short `PATH` and `claude` and `git`
  would be missing.
- `health(port)` is a plain HTTP/1.1 request with `Host: 127.0.0.1:<port>`. It returns the
  `workers` count from the JSON body, or nothing.

**Stop.** The worker goes first, so it can end its sessions (10 s grace), then the broker (5 s).
Each gets SIGTERM to its process group, a wait, then SIGKILL to the group for anything left.
A broker this app did not start is never stopped.

**Refresh.** Every 2 s the menu bar thread notices a broker of ours that exited (and stops the
worker), and a reused broker that stopped answering.

## Quit, close and signals

| Action | What happens |
|---|---|
| Close the window | The window hides. Muster stays in the menu bar |
| Open Muster, or click the Dock icon | The window shows again |
| Stop (menu) | Stops our worker and broker, then shows the setup page |
| Quit Muster (menu) | Stops our worker and broker, then exits. A reused broker keeps running |
| SIGTERM or SIGINT | The same path as Quit, so children stop |
| App exit event | Stops the children once more as a backstop |
| App killed with SIGKILL | Children keep running. The next launch reuses the broker through the lock |

## Menu bar

Built in `app/src/main.rs` with a template icon (`app/icons/tray.png`):

| Item | Behavior |
|---|---|
| Open Muster | Shows and focuses the window |
| Status line (disabled) | `Running on <port> · <n> workers`, with `, started elsewhere` for a reused broker; `Starting…` or `Stopped` otherwise. `<n>` is the health count |
| Start / Stop | Start when stopped; Stop when the broker is ours. Disabled for a broker started elsewhere and ignored while starting |
| Quit Muster | As in the table above |

## Window and IPC

- One window, `main`, 1280 by 820, at least 720 by 480. Hidden in the test modes.
- `on_navigation` allows only `tauri:` pages, `http://127.0.0.1` or `http://localhost` on the
  broker's current port, and `https://github.com` (sign-in and App creation). Any other
  `http` or `https` link opens in the person's browser with `open`.
- A `target=_blank` link to the broker's own pages opens in the same window. Any other new window
  is denied, and an `http` or `https` link in it opens in the browser.
- Commands: `status`, `choose_folder`, `start`. `app/build.rs` declares only these, and
  `app/capabilities/setup.json` grants them to the `main` window. The capability has no `remote`
  entry, so the broker's website on `http://127.0.0.1` gets no IPC.
- CSP: `default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'`.

## How `muster` is bundled

`tauri.conf.json` has `"bundle": { "active": false }`; Tauri's own bundler is not used.
`cargo xtask app` (`xtask/src/main.rs`):

1. Runs `cargo xtask build`: the web UI, then `target/release/muster`.
2. Runs `cargo build --release --manifest-path app/Cargo.toml`.
3. Writes `target/app/Muster.app` by hand: `Contents/Info.plist` (identifier `local.muster.app`,
   macOS 11 or newer), `Contents/MacOS/muster-app`, `Contents/MacOS/muster` (the sidecar) and
   `Contents/Resources/icon.icns`.

At run time the app finds `muster` next to its own executable. `MUSTER_BIN` overrides that, and
`muster` on `PATH` is the last fallback. The bundle is unsigned: no signing, notarization,
auto-update or start at login.

## Test modes

| Flag | What it does |
|---|---|
| `--smoke <data>` | Uses that data folder, no worker. Once started, checks health, prints `smoke: healthy on <port>` and quits through the Quit path. Exit 1 if not healthy |
| `--settings <file>` | Uses that settings file and never writes it. Used by `cargo xtask e2e` |

Both hide the window and pass `--vault-key-file`, so the broker keeps its vault key in a file
instead of the Keychain. Neither touches the person's own settings.

## Build and the smoke test

```sh
cargo xtask app                                   # target/app/Muster.app, unsigned
open target/app/Muster.app

cargo build -p muster                             # the smoke test needs the muster binary
cargo test --manifest-path app/Cargo.toml         # macOS only
```

`app/tests/smoke.rs` runs `muster-app --smoke <temp dir>` with `MUSTER_BIN` (or
`target/release/muster`, then `target/debug/muster`). It waits up to 90 s for the app to exit,
checks the exit code and the `smoke: healthy on <port>` line, then checks that the port is closed
and that `broker.lock` can be locked again.

The end-to-end run (`cargo xtask e2e`) also starts the app, with `--settings`, as the broker and
the `app-worker` worker, and checks that quitting with SIGTERM closes the port and ends the
worker. See [`../ci_cd/README.md`](../ci_cd/README.md).

## What is not checked

From `docs/projects/alpha-local/status.md`:
- Nobody has looked at the setup window or the menu bar by eye.
- A worker started from the app with real Claude Code. It is checked only with fake agents in
  `cargo xtask e2e`.
- The app in CI: it needs macOS and a window server, so no CI job builds or tests `app/`.
- Playwright drives the website in Chrome, not in the app's webview.

## Known limits

- One worker from the app at most. Run more with `muster worker` in a terminal.
- GitHub sign-in happens inside the app window, not in the person's browser.
- Dependabot alert for `glib` in `app/Cargo.lock` comes from Tauri's Linux code, which is never
  built on macOS.
- The setup page asks for "a Git repository" as the worker folder, but `muster doctor` refuses a
  folder inside a Git repository. Pick an empty folder outside any repository.
