# Git proxy

The Git proxy is how a worker's work reaches the forge. A worker clones, fetches and pushes over
smart HTTP to the broker at `http://127.0.0.1:7777/git/{secret}/repo.git`. The proxy reads the
ref commands of a push, applies the ref policy, inspects the pack, then forwards the exact bytes
upstream with the forge credential added. It holds no repository.

Why it exists: ADR-008 (one branch and one pull request per task, never `main`) and ADR-019 (a
transparent smart-HTTP proxy). The as-built URL and secret rules are in
[`contract.md`](../contract.md#git-adr-008-adr-019); this file does not repeat them. The design
was proven by spike SP-6 (`docs/projects/alpha-local/spikes/sp-6-github-and-git-proxy/`).

## Why a separate crate

`crates/git-proxy` (package `muster-git-proxy`) is a library with no broker types in it. It knows
only a secret, a `Binding` and an audit callback. That keeps three things apart:

- It is one of the two crates allowed to hold GitHub credentials (`GITHUB_HOLDERS` in
  `xtask/src/main.rs`, run in CI as `cargo xtask check-boundaries`). `muster-worker` may never
  reach it.
- Its parser reads raw worker bytes, so it has its own fuzz targets and proptests.
- Its tests run a real `git` client against a local upstream with no broker at all.

## Public surface

`crates/git-proxy/src/lib.rs` exports:

| Item | What it is |
|---|---|
| `GitProxy::new(resolve, audit, tmp_dir)` | Builds the proxy and one `reqwest::Client` (no redirects, 10 s connect timeout) |
| `GitProxy::router()` | An `axum::Router` with the three routes below, body limit off |
| `Resolve` | `Arc<dyn Fn(&str) -> Option<Binding>>`: secret to binding. Called on every request; must not block |
| `Binding` | `task`, `upstream` URL, `credential`, `limits` |
| `Credential` | The `Authorization` value added upstream. `basic(user, pass)` or `from_header`. Marked sensitive; `Debug` prints `Credential(..)` |
| `Limits` | `max_body` 100 MiB, `max_blob` 5 MiB, `max_drain` 64 MiB by default |
| `AuditHook`, `PushEvent`, `Decision` | One callback per push decision: task, refs, `Allowed` or `Refused(reason)`, bytes |
| `FakeUpstream`, `create_bare_repo`, `merge_into_main` | The stand-in forge (see below) |
| `pkt`, `scan` | Public only so the fuzz targets can call them |

## Request path

All three routes are in `crates/git-proxy/src/proxy.rs`. Each first calls `Resolve` on the
secret; `None` answers 403 `unknown or expired git secret`.

| Route | What the proxy does |
|---|---|
| GET `info/refs?service=...` | Only `git-upload-pack` and `git-receive-pack` (else 403, no dumb HTTP). Forwards upstream. For `git-receive-pack` with 200, reads the advertisement (at most 16 MiB) and adds the `no-thin` capability to the first ref line (`pkt::add_capability`) |
| POST `git-upload-pack` | Streams the body up and the answer back. No checks: a worker may fetch any branch |
| POST `git-receive-pack` | Spool, parse, policy, inspect, forward (below) |

Headers sent upstream (`upstream_headers`): only `Content-Type`, `Accept`, `User-Agent`,
`Git-Protocol` (and `Content-Encoding` for upload-pack), plus the binding's `Authorization`. The
worker's own `Authorization` is dropped. An upstream 401 or 403 becomes 502 (`streamed`), so git
never asks the worker for a password.

### One push, step by step (`receive_pack`)

1. **Encoding.** Any `Content-Encoding` other than `identity` is refused with 415 and audited.
2. **Spool.** `spool` writes the body to an unnamed temp file in `tmp_dir` (gone when closed). It
   keeps at most `max_body` bytes and the first 1 MiB (`HEAD_MAX`) in memory. Bytes past
   `max_body` are read and dropped so git can read the refusal. Past `max_body + max_drain` the
   request fails with 413 and the connection is cut.
3. **Parse.** `pkt::parse_push` reads `shallow` lines, the ref commands, the capabilities and any
   push options, and returns the pack offset. A `push-cert` line is refused. Ref commands that do
   not fit in 1 MiB are refused.
4. **Size.** A body over `max_body` is refused with an `ng` line per ref.
5. **Policy.** `policy::check_commands` (next section). Cheap: no pack is read.
6. **Pack inspection.** `pack::inspect` on the blocking pool (section after next).
7. **Audit.** `Decision::Allowed` is recorded before forwarding.
8. **Forward.** The spooled file is rewound and streamed upstream in 64 KiB chunks with
   `Content-Length` set to the bytes kept. The upstream answer streams back unchanged.

A body with no ref commands (git's auth probe, a lone flush-pkt) skips steps 5 to 7 and is
forwarded. Every refusal is a normal 200 `report-status` built by `pkt::rejection`: `unpack ok`,
then `ng <ref> <reason>` for each ref, inside side-band-64k or side-band when the client asked,
plus a band-2 line `muster git-proxy: push refused: <reason>`. Git prints
`! [remote rejected] <ref> (<reason>)`. Upstream is never contacted on a refusal.

```mermaid
sequenceDiagram
    participant W as Worker (git push)
    participant P as Git proxy (broker)
    participant B as Broker state
    participant U as Upstream (GitHub or fake forge)
    W->>P: GET /git/{secret}/repo.git/info/refs?service=git-receive-pack
    P->>B: resolve(secret)
    B-->>P: Binding (task, upstream, credential, limits)
    P->>U: GET info/refs + Authorization
    U-->>P: ref advertisement
    P-->>W: advertisement with no-thin added
    W->>P: POST git-receive-pack (commands + pack)
    P->>B: resolve(secret)
    P->>P: spool to temp file, parse_push, check_commands
    P->>P: scan::check, git index-pack in a temp repo, walk
    alt refused
        P->>B: audit git.push.refused (rule)
        P-->>W: report-status with ng lines
    else allowed
        P->>B: audit git.push.allowed
        P->>U: POST git-receive-pack, same bytes + Authorization
        U-->>P: report-status
        P-->>W: report-status (streamed)
    end
```

## How a secret becomes a binding

The broker side is `crates/broker/src/git.rs`.

- `Broker::new_secret` (in `crates/broker/src/relay.rs`) makes 32 random bytes as hex, stores it
  in `secrets` and `task_secret`, and saves it in the database. `git_url` builds the address.
- The router from `GitProxy::router` is merged in `crates/broker/src/api.rs` with no
  request-tracing layer, because the paths carry secrets. Spooled pushes and temp repositories go
  in `<data_dir>/git-tmp`, emptied at every broker start (`crates/broker/src/lib.rs`).
- `git_binding` resolves only when the secret is known, the task has not ended (`Merged`,
  `Failed`, `Stopped`) and the task's worker is connected right now. The upstream URL and
  credential come from the forge trait (`forge.upstream`). With no credential yet (after a
  restart), it returns `None` and starts `prepare_git` for the next try.
- `end_git` removes the secret when a task ends and calls `forge.release`. The GitHub forge
  revokes the task's installation token with `DELETE /installation/token`; the fake forge does
  nothing. `refresh_git` refreshes the credentials of running tasks every 60 s.
- The GitHub forge mints one installation token per task for one repository with `contents:write`,
  `pull_requests:write` and `metadata:read`, never `workflows` (`crates/broker/src/forge/github.rs`).
- The broker always uses `Limits::default()`.

## The ref policy

The proxy returns a reason string. The broker turns it into a rule id in `push_rule`
(`crates/broker/src/git.rs`) by matching words in the reason, and writes one audit line:
action `git.push.allowed` (route `passes through`) or `git.push.refused` (route `kept`), actor
`<worker>/<task>`, target the refs.

| Rule id | Refuses | Where | Reason git prints |
|---|---|---|---|
| `git.own-branch` | Any ref other than `refs/heads/muster/<task>`: `main`, another task's branch, notes, anything. Also the id of every allowed push | `policy.rs` | `only refs/heads/muster/<task> may be pushed by this task` |
| `git.no-tags` | Any `refs/tags/*` | `policy.rs` | `tags may not be pushed; only ... is allowed` |
| `git.no-delete` | Own branch with a zero new id | `policy.rs` | `deleting the branch is not allowed` |
| `git.no-push-options` | The `push-options` capability or any option | `policy.rs` | `push options are not allowed` |
| `git.one-ref` | Two commands for the own branch | `policy.rs` | `one ref per push` |
| `git.no-push-cert` | A signed push | `pkt.rs` | `cannot read the push: signed pushes (push-cert) are not supported` |
| `git.no-force-push` | The walk from the new tip does not reach the old tip, or ancestry cannot be shown | `pack.rs` | `not a fast-forward: ...` or `cannot prove ... is a fast-forward: ...` |
| `git.no-workflows` | Any tree or blob in the pack at or under `.github/workflows`, in any pushed commit | `pack.rs` | `changes under .github/workflows are not allowed (<path>)` |
| `git.size-limit` | Body over `max_body`, past the drain limit, a blob over `max_blob`, an entry or delta over the scan limits | `proxy.rs`, `scan.rs`, `pack.rs` | `... over the N byte limit ...`, `push is over N bytes; connection cut` |
| `git.push-check` | Anything else: unreadable commands, a corrupt or thin pack, a compressed body, a non-canonical tree mode, too many tree entries, the 30 s timeout, an inspection error | all | the reason as given |

If one ref in a multi-ref push is bad, every ref is refused; the others get
`another ref in this push was refused`. The proxy does not check that `old` is still the branch
tip. The upstream does that atomically (compare-and-swap in receive-pack).

## Pack inspection

`pack::inspect` in `crates/git-proxy/src/pack.rs` runs under `spawn_blocking` with a 30 s deadline.

1. **Empty pack.** Allowed only for a create or `old == new`. Moving the tip to a commit the server
   already has (backwards, or to `main`) is refused: ancestry cannot be shown.
2. **Bounded scan.** `scan::check` (`crates/git-proxy/src/scan.rs`) reads each entry header before
   anything is materialised. A whole object over `max(max_blob, max_body)` or a delta over
   `max_blob` (its data size or its declared result size) is refused. Each zlib stream is inflated
   no further than its declared size. Pack versions 2 and 3, SHA-1 or SHA-256 ids.
3. **Index.** `git init --bare` in a fresh temp directory under `tmp_dir`, then
   `git index-pack --stdin`. Git runs with an empty environment plus `PATH`, no system or global
   config. A thin pack fails here, which is why `no-thin` is advertised; a client that ignores it is
   refused as `pack is not self-contained or is corrupt`.
4. **Objects.** `cat-file --batch-all-objects` lists every object with its full size. A long-running
   `cat-file --batch` reads commits and trees.
5. **Ancestry.** Walk parents from the new tip through commits in the pack. Only `parent` lines
   right after `tree` count, as git reads them. Reaching `old` proves a fast-forward.
6. **Trees.** Walk only trees in the pack, each tree once by id, at most 200,000 entries in total.
   Any mode other than `100644`, `100755`, `120000`, `40000`, `160000` is refused. Objects not in
   the pack are ones the server has; they count as unchanged.
7. **Workflows**, then **blob size** with the path named when a pushed tree points at the blob.

The temp directory is deleted when `inspect` returns, on every path. An internal error refuses the
push (fail closed).

## Forwarding

The bytes sent upstream are the bytes received, read back from the spool file. The only changes
are on the headers (allowlist plus the credential) and on the receive-pack advertisement
(`no-thin`). Responses pass `Content-Type`, `Cache-Control`, `Expires` and `Pragma` back.

## FakeUpstream and the fake forge

`crates/git-proxy/src/upstream.rs`:

- `FakeUpstream::new(root, credential)` serves `<root>/<name>.git` with `git http-backend` as CGI.
  Every request must carry the exact credential, else 401. `pushes()` counts receive-pack bodies
  that carried more than a flush-pkt, so a test can prove a refused push never arrived.
- `create_bare_repo(path)` makes a bare repository with one empty commit on `main`.
- `merge_into_main(repo, branch, message)` makes a merge commit with `git merge-tree --write-tree`
  and moves `main` with a compare-and-swap `update-ref`. Already merged returns `main`; a conflict
  is `RepoError::Conflict`.

The broker's fake forge (`crates/broker/src/forge/fake.rs`) mounts `FakeUpstream` at
`/fake-forge` with a random credential and uses the two functions for its repository and its
merge button.

## Tests and fuzzing

| Where | What |
|---|---|
| `crates/git-proxy/tests/push.rs` | A real `git` client against the proxy and a `FakeUpstream` on 127.0.0.1. Clone and fetch, unknown secret (403), upstream refuses without the credential, create then fast-forward, refusals of `main`, another task's branch, force push (amend and backwards), delete, tag, multi-ref with one bad ref, workflow add, workflow in an earlier commit, workflow replace, oversize blob, oversize body, drain cut, push options, thin pack, stale `old` refused by the upstream. `gap_removing_the_whole_workflows_dir_is_not_seen` records the accepted gap. `overhead_50mb` is `#[ignore]` |
| `crates/git-proxy/tests/review.rs` | The four security review findings: extra `parent` header, zero-padded `040000` mode, tree bomb, delta bomb |
| `src/pkt.rs`, `src/scan.rs`, `src/pack.rs`, `src/upstream.rs` | Unit tests; proptests in `pkt.rs` (no panic on raw or framed junk, roundtrip, truncation) |
| `crates/broker/src/git.rs` | `rules_from_reasons` for `push_rule` |
| `crates/git-proxy/fuzz/` | Its own workspace. `parse_push` (parser, `rejection`, `add_capability`) and `scan_pack` (`scan::check` with 64 KiB limits). Run from `crates/git-proxy`: `cargo +nightly fuzz run parse_push -- -max_total_time=60`. Not run in CI |

## Differs from the spec, and known limits

- **Branch name.** ADR-008 and the security review (change 3, the T-05/T-17 test row) say
  `mesh/<task>`. The code, the Decisions table and `contract.md` use `muster/<task>`.
- **Storage paths.** The spec's Storage section says the proxy rejects a push that touches a
  storage path. The code checks blob size only; there is no storage path rule.
- **Two accepted gaps** (Decisions table, Build status card): deleting the whole
  `.github/workflows` folder is not seen, because the parent's `.github` tree is not in the pack;
  and a path re-pointed at an object the server already has looks unchanged. The second layer is a
  token without `workflows`, not tested against GitHub. A REST compare check comes after Alpha.
- **Fast-forward to an existing commit** is refused, even when it is a real fast-forward.
- **Allowed is audited before upstream answers.** A push the upstream then refuses (stale `old`)
  still has a `git.push.allowed` line.
- **Not audited:** a request body that fails to read (400) and a spool I/O error (500).
- **Rule ids come from matching reason text** in `push_rule`. Changing a reason in the proxy can
  silently move a refusal to `git.push-check`.
- **Untested:** shallow worker clones (`shallow` lines are passed on), SHA-256 repositories, and
  the whole GitHub half (non-thin pack accepted, token revoke, no-workflows token refusing a push).
- The fuzz targets are not run in CI. The tree parser (`parse_tree`) has no fuzz target, which
  SP-6 asked for.
- The `review.rs` header still says each test "fails against the current proxy"; the four
  findings are fixed and the tests now guard the fixes.

## Source map

| File | Holds |
|---|---|
| `crates/git-proxy/src/lib.rs` | Exports |
| `crates/git-proxy/src/proxy.rs` | Routes, `Binding`, `Credential`, `Limits`, spool, forward, audit hook |
| `crates/git-proxy/src/pkt.rs` | pkt-lines, `parse_push`, `add_capability`, `rejection` |
| `crates/git-proxy/src/policy.rs` | `allowed_ref`, `check_commands` |
| `crates/git-proxy/src/scan.rs` | `scan::check`, the bounded entry-header scan |
| `crates/git-proxy/src/pack.rs` | `inspect`: temp repo, index-pack, ancestry, trees, workflows, blob size |
| `crates/git-proxy/src/upstream.rs` | `FakeUpstream`, `create_bare_repo`, `merge_into_main` |
| `crates/git-proxy/fuzz/fuzz_targets/` | `parse_push.rs`, `scan_pack.rs` |
| `crates/broker/src/git.rs` | `proxy`, `git_binding`, `git_audit`, `push_rule`, `end_git`, `refresh_git` |
| `crates/broker/src/forge/` | `upstream`, `prepare`, `release` per forge |
