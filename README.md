# Muster

A website (the **broker**) plus a **worker** process for each folder or computer you give it.
You chat with the **communicator**, a Claude session the broker runs. It splits work
across your workers, and every task comes back as a **pull request** on one GitHub repository.

The broker is plumbing, not a language model: relay, vault, policy, audit log, Git proxy and
storage for large files. The backbone is Rust.

> Status: **Alpha local (macOS).** The broker runs on your Mac at localhost; each terminal tab is a
> worker. What works and what does not: `docs/projects/alpha-local/status.md`.

## Run it

You need git 2.38 or newer and Claude Code signed in on this Mac. Rust (stable) and pnpm are only
needed to build.

**1. Build** (about 1 minute):

```sh
cargo xtask build
```

You should see `target/release/muster`. Check this Mac before going further:

```sh
mkdir -p ~/muster-workers/one && cd ~/muster-workers/one
/path/to/target/release/muster doctor          # add --login-check to also test the Claude sign-in
```

Every line should say `ok`. A `fix:` line says what to do.

**2. Run the broker** (leave this tab open):

```sh
target/release/muster broker --fake-forge ~/some/test-repo
```

Open <http://127.0.0.1:7777>. Home says "No workers yet" and shows the command for step 3.

**3. Run a worker** in a new terminal tab, one tab per worker, each in its own folder:

```sh
cd ~/muster-workers/one && /path/to/target/release/muster worker
```

The tab prints a code. The same code appears on Home: press **Yes, same code**. The worker then
shows on the graph, and you can ask the communicator on the right for a task.

`--fake-forge` keeps pull requests in a local copy of the repository, so nothing reaches GitHub.
To use a real GitHub repository, follow `docs/engineering/setup.md`. What works and what does not:
`docs/projects/alpha-local/status.md`.

**Watch a session from another terminal** on the worker's computer: `muster attach <session>`
(the session id is on the website). Ctrl-] then `d` detaches. Ctrl-] then `c` takes control
after a confirmation; typing then reaches the agent and is recorded.

### If something goes wrong

- **`binding 127.0.0.1:7777` fails:** another program uses the port. `lsof -i :7777`, or run
  `muster broker --port 7778` and `muster worker --broker ws://127.0.0.1:7778/worker`.
- **No code appears on the website:** check the broker tab is still running and the worker uses
  the same port. Reload the page.
- **A task fails at once with "Not logged in":** run `claude` in a terminal and sign in (`/login`).
- **Merging fails on the fake forge:** git is older than 2.38. `brew install git`.
- **The worker folder is inside a repository, or is your home folder:** use an empty folder such as
  `~/muster-workers/one`. Each worker gets its own clone.
- Run `muster doctor` again: it checks all of these.

## Run it as a Mac app

```sh
cargo xtask app          # web UI, muster, then target/app/Muster.app (unsigned)
open target/app/Muster.app
```

The first launch asks for a data folder (default `~/Library/Application Support/Muster`) and,
optionally, a worker folder. It runs `muster doctor` and shows any `fix:` line in the window.
Then it starts the broker on 127.0.0.1 (7777 when free) and shows the website. The menu bar icon
has Open Muster, the status, Start/Stop and Quit. Closing the window keeps Muster in the menu bar.
Quit stops the broker and the worker it started.

If a broker already runs on the same data folder, the app opens that one and leaves it running.
Logs are in `<data folder>/logs/`. The app's own test: `cargo build -p muster && cargo test
--manifest-path app/Cargo.toml` (macOS only). Design: ADR-027.

## End-to-end check

```sh
cargo xtask e2e          # add --no-build to skip the build
```

It runs the owner's test script with no manual step:
- The Mac app starts the broker and a worker, and three more workers run in terminal-like ptys.
- Playwright drives the website in your installed Google Chrome, headless.
- The agents and the communicator are scripted fakes.

It prints a pass/fail table and the folder with screenshots and logs. macOS only.

## Where things are
| Path | What |
|---|---|
| `docs/README.md` | The map of the docs and the rule for each folder |
| `docs/product/spec/SPEC.md` | The implementation spec: decisions, parts, data model, flows, requirements, crate map, spikes |
| `docs/product/adr/` | One Architecture Decision Record per **Decided** row of the spec's Decisions table |
| `docs/product/prototype/` | Clickable prototype. Open `prototype.built.html` in a browser (`#live` for the seeded mesh, `#spec` for the spec) |
| `docs/engineering/` | How it is built now: architecture, the contract, components, flows, CI, setup |
| `docs/projects/` | Work in flight. `alpha-local/` holds the build order, the status and the spikes |
| `docs/audits/` | Dated reviews of the design and the prototype, never edited |
| `docs/research/` | Research notes behind the decisions. Tagged [F]/[S]/[B]; notes, not facts |
| `CLAUDE.md` | Rules for agents and people working in this repo |

## Order of authority
1. The Decisions table in `docs/product/spec/SPEC.md` (only rows marked **Decided** are settled)
2. The prototype (behavior, layout, words)
3. `docs/engineering/` (how it is built; must match the code)
4. The research notes and audits

If two disagree, fix the lower one.

## Checks
Every push to `main` and every pull request runs, and each must pass:
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (then a check that `web/src/gen` is
committed), `cargo xtask check-boundaries`, `cargo deny check`, `cargo audit`, and for `web/`
`pnpm typecheck`, `pnpm test` and `pnpm build`. Details: `docs/engineering/ci_cd/README.md`.

## Crates
Five crates for the first build (the module names inside follow the old crate plan, so a module
can be split back out when a spec feature needs it):

| Crate | What it is |
|---|---|
| `crates/proto` | Wire types, IDs and errors. No I/O. Types for the web UI come from here (ts-rs). |
| `crates/broker` | The website: relay, registry, policy, vault, audit, forge (GitHub and a fake for tests), API, SQLite. |
| `crates/git-proxy` | Smart-HTTP Git proxy with the ref policy. Separate because it is security-critical and fuzzed. |
| `crates/worker` | The worker process: pairing, pty sessions, worktrees, event channel. |
| `crates/muster` | The one binary: `muster broker`, `muster worker`, `muster doctor`. |

`xtask` holds repo tasks. `web/` holds the SPA.

The boundary rules are enforced by `cargo xtask check-boundaries`, not just written down:
- `proto` never touches the network or the clock: its `clippy.toml` bans `Instant::now`,
  `SystemTime::now`, `thread::sleep` and `std::net`, and it may not reach `tokio`, `hyper` or
  another network crate.
- Only `broker` and `git-proxy` may depend on GitHub credential crates (`octocrab`),
  and `worker` may not reach either of them.
- Every crate is reachable from the `muster` binary.

## Setup
Run `scripts/setup.sh` once after cloning. It installs the commit-msg hook that checks
messages against `docs/engineering/ci_cd/commit-style.md`.
