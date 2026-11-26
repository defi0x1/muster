# CLAUDE.md

Rules for any agent (or person) working in Muster (see ADR-011 for the name).

## Order of authority
1. **Decisions table** in `docs/spec/SPEC.md`. Only rows with status **Decided** are settled.
   Each Decided row has an ADR in `docs/adr/`.
2. **The prototype** in `docs/prototype/` for screens, states, layout and words.
3. **Research** in `docs/research/`. Notes tagged [F]/[S]/[B], not facts. Verify before relying on them.

If two sources disagree, the higher one wins; fix the lower one in the same PR.

## Do not build around Open items
Rows marked **Recommended** or **Open** are not settled. Do not write code that assumes an answer
to them. In particular these wait for spikes:
- How a machine uses a lease: short-lived credential vs loopback proxy (SP-1, SP-1b)
- Driving an agent from a worker (SP-2)
- Pause vs re-queue after sleep (SP-3)
- Relay and enrollment (SP-4)
- Windows: WSL2 vs native sandbox (SP-5)

If a task needs one of these answered, stop and raise it instead of picking.

## No product code yet
Do not write product code until the spec and the prototype are locked by the owner.

## Words
Use the Vocabulary table in `docs/spec/SPEC.md` for anything a person sees.
It is **communicator**, never orchestrator. **Pull request**, **task**, **machine** or **worker**.

## Git
- During development, commit straight to `main`. Small commits, one thing each.
  Pull requests come back when the owner says so.
- A spec change is its own commit that touches `docs/spec/` (plus an ADR when a decision changes).
- This is about working on this repo. Muster itself still gives every task its own branch and
  pull request and never lets an agent push to `main` (ADR-008).
- Large files never go in Git; they belong in the separate storage (see ADR-009).
- Commits (and pull requests, when used) follow `docs/COMMIT-STYLE.md`: one short line like `add: worker enrollment token`,
  no tool signature, no `Co-Authored-By`. Run `scripts/setup.sh` once after cloning to install the
  commit-msg hook; CI runs the same check on every pull request title and commit.
