# Build order

The first build is **Alpha local (macOS)** from `docs/product/spec/SPEC.md` ("First build: Alpha local").
The broker runs on the owner's Mac at localhost. Each terminal tab runs `muster worker` in its own
folder with Claude Code in a pty. Every task comes back as a pull request, and a push to main is refused.

Done means the spec's test script passes:
first worker visible within 2 minutes of running the command; three workers busy at once without
touching each other's branches; real worker to worker messages on the graph and in the audit log;
one pull request per task; a push to main is refused; closing a tab shows the worker offline and
nothing hangs.

Out for now (do not build): QUIC and the TCP 443 fallback, Linux and Windows, the shared storage
layer beyond a worker's own area, full sandbox hardening, several people, a cloud broker, a web IDE,
agents other than Claude and Codex.

## Order

| Step | Work | Waits for | Notes |
|---|---|---|---|
| a | SP-2 (agent in a pty with structured events), SP-1 (lending a login) | nothing | Run in parallel |
| b | SP-6 (GitHub sign-in on localhost, transparent Git proxy) | nothing | Local proxy part first; the GitHub parts need a GitHub App |
| c | broker core, worker process, pairing, in-process relay | a | Security tests first: session token binding (T-06) |
| d | one session end to end: task, worktree, branch, push through the Git proxy, pull request | b, c | Security tests first: Git proxy ref policy (T-05, T-17) |
| e | graph and live session view (web/) | c | Screens and words from `docs/product/prototype/` |
| f | communicator and plans | d | Where it runs is Recommended, not Decided |
| g | worker to worker messages and the review flow | c | Broker sets the caller; every call in the audit log |
| h | approvals | a, f | Tab and website stay in sync (SP-2 result) |
| i | own sessions and the session tree | d | F-8 |
| j | hardening from the security tests | all | Token binding and the ref policy first |

Rules that apply at every step: audit writes are batched (group commit); frames are capped near 16 KB
with bounded bytes in flight; bulk data never rides the tunnel; the first reconnect retry is
immediate, then jittered, with a backoff cap of 5 to 10 seconds. The benchmark in
`docs/research/bench/` becomes a CI regression check.

## Later builds

Kept from the earlier plan, after the Alpha works: broker-vault with restart survival (SP-1b),
mesh-session over QUIC with the fallback (SP-4), mesh-ca with real certificates, agent-sandbox for
Linux and Windows (SP-5), sleep and resume (SP-3), cas and the shared storage layer, audit anchoring
and audit-verify, forge-github merge queue, updater with signing, cross-site performance (SP-7).

## Checks the spec lists that have no spike yet

| Check | Before |
|---|---|
| gix push and sparse checkout | git-ops |
| Merge-queue API coverage in octocrab | forge-github merge queue |
| Signing and notarization on macOS | updater, worker-tray |
