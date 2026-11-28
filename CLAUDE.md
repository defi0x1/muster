# CLAUDE.md

Rules for any agent (or person) working in Muster (see ADR-011 for the name).

## Order of authority
1. **Decisions table** in `docs/product/spec/SPEC.md`. Only rows with status **Decided** are settled.
   Each Decided row has an ADR in `docs/product/adr/`.
2. **The prototype** in `docs/product/prototype/` for screens, states, layout and words.
3. **Engineering** in `docs/engineering/`: how the system is built now. It must match the code;
   a change that makes it wrong updates it in the same commit.
4. **Research** in `docs/research/` and **audits** in `docs/audits/`. Notes tagged [F]/[S]/[B],
   not facts. Verify before relying on them.

If two sources disagree, the higher one wins; fix the lower one in the same PR. Audits and
`docs/projects/finished/` are never edited; a correction is a new dated audit.
What each docs folder is for: `docs/README.md`.

## Do not build around Open items
Rows marked **Recommended** or **Open** are not settled. For the first build, agentics-70 (the spec
session, deciding for the owner on 2026-11-27) settled these; follow them and do not reopen them:
- Transport: WebSocket over localhost, broker bound to 127.0.0.1. No QUIC, no fallback, no mTLS yet.
- Pairing: ed25519 key pair in the worker's folder, code confirmed on the website, a signed challenge
  on every connection, session tokens bound to the connection, caller identity set by the broker.
- Login: the session uses the login on the computer first; the broker lends one only once SP-1 shows how.
- After sleep: pause, as the prototype shows.
- Sandbox: none yet. The cwd is the worktree, the environment is an allowlist, no GitHub token on a worker.
- Agents: Claude only until Codex is installed and tested.

Anything else that is Open: stop and raise it instead of picking.

## Product code
The owner locked the spec and the prototype on 2026-11-27. Build the first build, Alpha local
(macOS), in the order of `docs/projects/alpha-local/plan.md`. Nothing the spec lists as Out for now.
Build the least code that meets the spec and the test script. Add a trait only where the spec calls
for one (Clock and Transport injection, OS-specific code).

## Words
Use the Vocabulary table in `docs/product/spec/SPEC.md` for anything a person sees.
It is **communicator**, never orchestrator. **Pull request**, **task**, **worker** (never machine).

## Git
- During development, commit straight to `main`. Small commits, one thing each.
  Pull requests come back when the owner says so.
- A spec change is its own commit that touches `docs/product/spec/` (plus an ADR when a decision changes).
- This is about working on this repo. Muster itself still gives every task its own branch and
  pull request and never lets an agent push to `main` (ADR-008).
- Large files never go in Git; they belong in the separate storage (see ADR-009).
- Commits (and pull requests, when used) follow `docs/engineering/ci_cd/commit-style.md`: one short line like `add: worker enrollment token`,
  no tool signature, no `Co-Authored-By`. Run `scripts/setup.sh` once after cloning to install the
  commit-msg hook; CI runs the same check on every pull request title and commit.
