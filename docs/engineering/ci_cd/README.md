# CI and checks

What runs on every change, what each check enforces, and how to run it locally. Commit rules are
in [`commit-style.md`](commit-style.md).

## Workflows

Two workflows in `.github/workflows/`. Every job runs on `ubuntu-latest` with
`permissions: contents: read`.

**`ci.yml`** runs on every pull request and on every push to `main`. `RUSTFLAGS` is `-D warnings`
for all jobs, so any compiler warning fails the build.

| Job | Command | What it enforces |
|---|---|---|
| `fmt` | `cargo fmt --all --check` | rustfmt layout in every workspace crate |
| `clippy` | `cargo clippy --workspace --all-targets --locked -- -D warnings` | clippy lints, the workspace lint levels, and the banned clock and network calls in `crates/proto/clippy.toml` |
| `test` | `cargo test --workspace --locked`, then `git diff --exit-code web/src/gen` | every Rust test; the generated TypeScript types match `crates/proto` |
| `web` | `pnpm install --frozen-lockfile`, `pnpm typecheck`, `pnpm test`, `pnpm build` (in `web/`, Node 22) | the lockfile, TypeScript, the Vitest tests, the production build |
| `boundaries` | `cargo xtask check-boundaries` | the crate dependency rules below |
| `deny` | `cargo deny check` (`EmbarkStudios/cargo-deny-action@v2`) | `deny.toml`: advisories, licenses, bans, sources |
| `audit` | `cargo audit` | RustSec advisories for `Cargo.lock` |

**`commit-style.yml`** runs on pull requests (opened, edited, synchronize, reopened). It checks
the pull request title and every commit between the base and the head with
`scripts/check-commit-msg.sh`.

Not in CI:
- Path filters. Every job runs on every change.
- `pnpm audit`.
- The macOS app (`app/`, its own workspace) and its smoke test: they need macOS and a window
  server.
- `cargo xtask e2e`: macOS only, needs Chrome.
- The git-proxy fuzz targets (`crates/git-proxy/fuzz/`, its own workspace).
- The commit style of commits pushed straight to `main`. Only the local hook checks those.

## Boundary rules

`cargo xtask check-boundaries` (`xtask/src/main.rs`) reads `cargo metadata` and walks the graph
of normal dependencies (dev and build dependencies are left out).

| Rule | Check |
|---|---|
| Pure crates never touch the network or the clock | `muster-proto` may not reach, directly or through another crate, `tokio`, `async-std`, `smol`, `mio`, `socket2`, `hyper`, `hyper-util`, `reqwest`, `ureq`, `quinn`, `axum`, `tower`, `rustls`, `tokio-rustls`, `tungstenite`, `tokio-tungstenite`, `yamux`, `octocrab` or `object_store` |
| Only some crates hold GitHub credentials | Only `muster-broker` and `muster-git-proxy` may depend directly on `octocrab` |
| Workers never depend on the credential holders | `muster-worker` may not reach `muster-broker` or `muster-git-proxy` |
| One binary | Every workspace crate except `xtask` must be reachable from `muster` |

It prints `boundaries ok`, or one `boundary violation:` line per problem and exits non-zero.

The other half of the first rule is in `crates/proto/clippy.toml`: it bans `Instant::now`,
`SystemTime::now`, `thread::sleep`, `TcpStream::connect`, `TcpListener::bind`, `UdpSocket::bind`,
`to_socket_addrs`, and the `std::net` socket types. The `clippy` job enforces it.

## Lint rules

From `[workspace.lints]` in the root `Cargo.toml`. Every crate has `[lints] workspace = true`.

| Lint | Level |
|---|---|
| `unsafe_code` | deny |
| `clippy::all` | warn (a failure in CI, through `-D warnings`) |
| `clippy::unwrap_used` | deny |
| `clippy::expect_used` | deny |

`clippy.toml` at the root and in `crates/broker`, `crates/proto` and `crates/worker` sets
`allow-unwrap-in-tests` and `allow-expect-in-tests`, so tests may unwrap. A crate with its own
`clippy.toml` has to repeat those two lines, since clippy reads only the nearest file.
`app/Cargo.toml` repeats the same lint levels because it is outside the workspace.

## Dependency policy

`deny.toml`:
- **Advisories:** unmaintained crates fail (`unmaintained = "all"`), yanked crates fail. Accepting
  one needs an `ignore` entry with a reason.
- **Licenses:** MIT, Apache-2.0 (also with the LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC,
  Unicode-3.0, Zlib and CDLA-Permissive-2.0 (for `webpki-roots`). Our own unpublished crates are
  skipped.
- **Bans:** wildcard versions are denied; several versions of one crate only warn.
- **Sources:** crates.io only; any other registry or Git source is denied.

Shared versions live in `[workspace.dependencies]` in the root `Cargo.toml`.

## Generated TypeScript types

- The wire types in `crates/proto` derive `ts_rs::TS` with `#[ts(export)]`.
- `.cargo/config.toml` sets `TS_RS_EXPORT_DIR` to `web/src/gen`, so `cargo test -p muster-proto`
  (or the whole workspace) writes one `.ts` file per type there.
- The `test` job runs the tests, then `git diff --exit-code web/src/gen`. A proto change without
  the regenerated files fails CI.
- `git diff` does not see new untracked files, so a brand-new type whose file was never committed
  passes this check; the `web` job's `tsc` fails only if the UI imports it.

## Test layers

| Layer | Where | What is real, what is fake |
|---|---|---|
| Rust unit tests | `#[cfg(test)]` modules in `crates/*/src` (for example `crates/git-proxy/src/pkt.rs`, `crates/worker/src/session.rs`, `crates/muster/src/doctor.rs`) | Pure functions, no processes |
| Broker integration | `crates/broker/tests/` | A real broker on port 0, fake workers over real WebSockets (`tests/common/mod.rs`); a fake `claude` for the communicator (`tests/fake-claude.py`) that calls the real MCP server; the fake forge (`crates/broker/src/forge/fake.rs`) with real `git`; a local fake GitHub (`github.rs`); a fake upstream for the lent login (`lease.rs`) |
| Git proxy | `crates/git-proxy/tests/` | Real `git` against a local `git http-backend` through the proxy; `proptest` in the crate |
| Worker integration | `crates/worker/tests/` | A fake broker and a fake agent (`fake_agent.py`, `fake_agent.sh`), a local bare repository |
| Security review | `review*.rs` in the three test folders | One test per finding of the 2026-11-27 review; each failed before its fix |
| Web unit | `web/src/*.test.ts` (Vitest) | Pure modules only (see [`../web/README.md`](../web/README.md)) |
| App smoke | `app/tests/smoke.rs` | The real app and broker; macOS only, not in CI (see [`../app/README.md`](../app/README.md)) |
| End to end | `cargo xtask e2e` | See below; macOS only, not in CI |

No test uses real Claude, real GitHub or the real Anthropic API.

## End-to-end run

`cargo xtask e2e` (`xtask/src/e2e.rs`, `web/e2e/`). `--no-build` skips the build.

1. Build: `cargo xtask build`, then the app.
2. Make a run folder `muster-e2e-<time>` in the temp directory with `data/`, `logs/`, `agents/`
   and four worker folders.
3. Start the app with `--settings`: it starts the broker on that data folder and the worker
   `app-worker`. Wait up to 60 s for the port in `broker.lock` to pass `/api/health`.
4. Start `coder`, `reviewer` and `tester`, each as `muster worker` under `script -q -F`, so each
   has a pty and a transcript like a terminal tab.
5. Run Playwright (`web/e2e/playwright.config.ts`): the installed Chrome, headless, 1440 by 900,
   one test with soft steps. `web/e2e/owner.e2e.ts` writes `results.json`.
6. Quit the app with SIGTERM: the port must close and `app-worker` must end. Close the tabs with
   SIGHUP. Nothing whose command line names the run folder may be left.
7. Print the table and write `results.md`, screenshots and logs in the run folder.

`MUSTER_AGENT_CMD` points the workers at `crates/worker/tests/fake_agent.py` and
`MUSTER_COMMUNICATOR_CMD` points the broker at `crates/broker/tests/fake-claude.py`.

- **Real:** the app, the broker, the four worker processes and their ptys, pairing (the code on
  the website is checked against each tab's transcript), the relay, the audit log, the Git proxy,
  `git push` and the fake forge's merge, `muster attach` in a pty, the website in Chrome, and
  SIGSTOP and SIGCONT for pause.
- **Fake:** the agents, the communicator, and the forge (no GitHub).
- **Also checked:** no console errors on any page, and no word the spec's Vocabulary replaces
  (the `FORBIDDEN` pattern in `web/e2e/owner.e2e.ts`) on the pages it checks.
- **Not covered:** the app's window and menu bar.

## Commit messages

- `scripts/setup.sh` installs `.git/hooks/commit-msg`, which runs `scripts/check-commit-msg.sh`
  on the message file. CI runs the same script on pull request titles and commits.
- The script skips Git's own `Merge ` and `Revert "` subjects, and drops `#` lines.

| Fails when |
|---|
| The subject is empty, longer than 72 characters, or ends with a period |
| A `verb:` or `verb(scope):` prefix is followed by a capital letter |
| The message has `Co-Authored-By`, `Generated with`, `noreply@anthropic.com` or the word Claude (any case) |
| The message has the word AI |
| The message has one of the eight banned words listed under "Never" in `commit-style.md`, in any form |
| The message has an em dash or an emoji |
| The body is a bullet or numbered list |

Because of the Claude rule, a commit about the Claude driver has to name it another way.
The format, verbs and length targets are in [`commit-style.md`](commit-style.md).

## Run each check locally

From the repository root. Rust comes from `rustup`; if `cargo` is not on `PATH` (for example a
keg-only Homebrew `rustup`), put rustup's `bin` folder on `PATH` first.

```sh
scripts/setup.sh                                   # once: the commit-msg hook
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked && git diff --exit-code web/src/gen
cargo xtask check-boundaries
cargo deny check                                   # needs cargo-deny
cargo audit                                        # needs cargo-audit
pnpm --dir web install --frozen-lockfile
pnpm --dir web typecheck && pnpm --dir web test && pnpm --dir web build
cargo build -p muster && cargo test --manifest-path app/Cargo.toml   # macOS only
cargo xtask e2e                                    # macOS only, needs Chrome
printf 'add: worker enrollment token\n' | scripts/check-commit-msg.sh -
```

The Rust integration tests need `git` (2.38 or newer for the fake forge's merge) and `python3`
for the fake agents and the fake `claude`.
