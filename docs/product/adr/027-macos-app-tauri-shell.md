# ADR-027: The macOS app is a small Tauri 2 shell around the `muster` binary

- **Date**: 2026-11-27
- **Status**: Accepted
- **Source**: decided by the spec session for the owner (self-hosting as an app, not only from a terminal).

## Context

The owner wants to run Muster as a Mac app. The broker already serves the whole website on
127.0.0.1, and `muster doctor` already checks the Mac. A second UI, or moving the broker into the
app process, would duplicate both and widen what has to be reviewed.

## Decision

`app/` is a Tauri 2 app in its own Cargo workspace, so the main workspace and Linux CI never build
Tauri. It does not link any Muster crate. It starts the bundled `muster` binary (the sidecar) as
child processes: `muster broker` on 127.0.0.1 (port 7777 when free, else a free port), and at most
one `muster worker` on a folder the person picks. Its window shows the broker's own website.

- The only local page is first-run setup (data folder, optional worker folder, doctor's `fix:`
  lines). Only that page may call the app's three commands; the broker's website gets no IPC.
- The window may show the broker's port and github.com (sign-in, App creation). Every other link
  opens in the person's browser.
- Quit and Stop use the worker's stop path: SIGTERM to the child's process group, wait, SIGKILL.
- One broker per data folder: `muster broker` holds `<data>/broker.lock`, which records its port.
  A second broker is refused with that port, and the app reuses a running broker instead of
  starting one (and leaves it running on Quit).
- `/api/health` (no sign-in, counts only) feeds the menu bar status.
- `cargo xtask app` builds an unsigned `target/app/Muster.app`. No signing, notarization,
  auto-update, auto-start or telemetry.

## Consequences

- No change to the broker's rules: 127.0.0.1 only, the Host check, the vault key in the Keychain.
- The app is a separate build. CI does not run its smoke test; it needs macOS and a window server.
- If the app is killed (not quit), its children keep running. The lock lets the next launch reuse
  the broker.
- GitHub sign-in happens inside the app's window, not in the person's browser.
