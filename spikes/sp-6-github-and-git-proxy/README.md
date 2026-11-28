# SP-6: Sign in with GitHub, install the App, and the transparent Git proxy

**Status:** local part done (Git proxy). GitHub part not run yet.  
**Unblocks:** crates/git-proxy, the ref policy (Security review change 3, T-05, T-17), S-01, S-03  
**Sources:** `docs/product/spec/SPEC.md` (Decisions: Git proxy rows; System parts: Git proxy; Storage: keeping
Git and storage apart; Security review change 3; Tests: Git proxy ref-policy test; Technical spikes:
SP-6), `docs/product/adr/008-git-branch-and-pr-per-task.md`

The cross-site performance spike that used this number before is now SP-7 (`sp-7-cross-site-performance/`).
This folder covers the SP-6 row of the spec's Technical spikes table.

## Question

Can a proxy that holds no repository take an unchanged `git push` over smart HTTP, read the ref
commands, add the credential, enforce the ref policy, and forward the stream to the upstream?
The policy: only `refs/heads/muster/<task>` for the task bound to the request; no `main`, other
tasks' branches, tags, deletes, push options, force pushes, changes under `.github/workflows/`,
or blobs over the size limit; a multi-ref push with one bad ref fails as a whole.

The GitHub half of SP-6 (App user authorization during install, sign-in token lifetime and refresh,
removing the App or a repository, `DELETE /installation/token`, branch protection on a personal
private repository) was skipped on the owner's instruction: **not tested, needs GitHub.**

## Experiment

A standalone Cargo project (tokio, axum 0.8, reqwest 0.12). About 1,000 lines of code plus 500 of tests.

| Part | File | What it does |
|---|---|---|
| Upstream (stands in for GitHub) | `src/upstream.rs` | `git http-backend` as CGI over a bare repo. Refuses any request without a fixed Basic credential. Counts receive-pack POSTs that carry commands, so a test can prove a refused push never reached it. |
| Proxy | `src/proxy.rs` | Task bound by path: `/task/<task>/<repo>.git/...`. The worker sends no credential; the proxy drops any Authorization header and adds its own. `GET info/refs` and `POST git-upload-pack` stream through unchanged. The receive-pack advertisement gets `no-thin` added. `POST git-receive-pack` is read in full (with a size cap), checked, then the exact bytes are forwarded. |
| Parser | `src/pkt.rs` | pkt-lines, `old new ref\0caps` commands, `shallow` lines, push options, `push-cert` (refused). Builds the refusal: side-band-64k `report-status` with `unpack ok` and one `ng <ref> <reason>` per ref, plus a band-2 line that git prints as `remote:`. |
| Policy | `src/policy.rs` | Checks that need only the commands: the ref name, deletes, push options, one ref per push. |
| Pack inspection | `src/pack.rs` | `git init --bare` in a temp dir, `git index-pack --stdin`, `cat-file --batch-all-objects` for full object sizes, `cat-file --batch` to read commits and trees. Only objects in the pack are read. The temp dir is deleted after every push (tests assert it). |
| Tests | `tests/push.rs` | Real `git` 2.56.1 client, with no global config and no credential helper, against the proxy and the upstream on 127.0.0.1. One fresh upstream per test under the session scratchpad `sp6/`. |
| Fuzz | `fuzz/fuzz_targets/parse_push.rs`, proptests in `src/pkt.rs` | Raw bytes into `parse_push`, `rejection` and `add_capability`. |

Run: `cargo test` (19 integration tests plus 7 parser tests);
`cargo test --release --test push -- --ignored --nocapture overhead` (50 MB push);
`cargo +nightly fuzz run parse_push -- -max_total_time=60`.

### How the pack checks work without a repository

`git push` packs the objects reachable from `new` but not from refs the server advertised. Since
the proxy advertises `no-thin`, the client does not use objects only the server has as delta bases,
so `git index-pack --stdin` can resolve every object from the pack alone. An object that is **not**
in the pack is one the client believes the server already has. The proxy treats it as unchanged
and never reads it.

- **Fast-forward.** Walk parents from `new` through commits that are in the pack. If the walk reaches
  `old`, it is a fast-forward. If it ends at commits outside the pack without meeting `old`, the
  push is refused as a force push. That `old` is still the branch tip is **not** checked by the
  proxy: receive-pack does that atomically (compare-and-swap on the ref), and a test shows the
  upstream refusing a stale `old` with `ng ... incorrect old value provided`.
- **Workflows.** Walk each pushed commit's tree, going down only into trees that are in the pack.
  Any tree or blob in the pack at `.github/workflows` or below means that path changed.
- **Blob size.** Every blob in the pack, with its full size (not the delta size), against the limit.
  The path is named when a pushed tree points to the blob.

## What decides it

- **Pass**: every case in the spec's "Git proxy ref-policy test" row behaves correctly with a real
  `git push`. Refused pushes print our reason and never reach the upstream. Allowed pushes and
  clone/fetch work with no credential on the worker. Overhead on a 50 MB push is small (under about 10%).
- **Partial**: the ref checks work but some pack checks cannot be done without the base objects.
  Name them and the fallback.
- **Fail**: git clients cannot be made to send a self-contained pack, or forwarding changes the stream
  so that the upstream refuses it.

## Result

**Partial pass, leaning Pass: the transparent proxy works.** It reads the ref commands, adds the
credential, enforces the policy and forwards unchanged bytes. Every case in the spec's test row
passes with a real `git push`. One narrow workflow case cannot be seen from the pack alone (below),
and the GitHub half is not tested.
Run on 2026-11-27: macOS 26.6.2, Apple M4 Pro, git 2.56.1, rustc 1.96.0.

### Cases

| Case | Verdict | What git printed / what was checked |
|---|---|---|
| Clone and fetch through the proxy, no credential on the worker | Pass | Protocol v2 upload-pack streams through. The `Git-Protocol` header is forwarded. Upstream refuses the same URL without the credential. |
| Allowed: create `muster/<own>`, then fast-forward | Pass | Both forwarded. Includes a `.github/CODEOWNERS` change (in `.github` but not in workflows: allowed). |
| Refused: `main` | Pass | `! [remote rejected] main -> main (only refs/heads/muster/t1 may be pushed by this task)` |
| Refused: other task's branch (even a fast-forward) | Pass | Same reason, on `muster/other-task`. |
| Refused: force push (amend) | Pass | `(not a fast-forward: 36ea6bbb3c is not an ancestor of 30b8240db3 (force push is not allowed))` |
| Refused: force push backwards (reset to an older commit) | Pass | The pack is empty, so ancestry cannot be shown: `(cannot prove ... is a fast-forward: new tip is not in the pack)` |
| Refused: delete | Pass | `! [remote rejected] muster/t1 (deleting the branch is not allowed)` |
| Refused: tag | Pass | `(tags may not be pushed; only refs/heads/muster/t1 is allowed)` |
| Refused: multi-ref push with one bad ref | Pass | Bad ref gets its reason, the good one `(another ref in this push was refused)`. Upstream did not get `muster/t1` either. |
| Refused: `.github/workflows/x.yml` added | Pass | `(changes under .github/workflows are not allowed (.github/workflows/x.yml))` |
| Refused: workflow changed in an earlier commit, restored at the tip | Pass | Every pushed commit is checked, not just the tip. |
| Refused: one workflow deleted and another added | Pass | Names `.github/workflows/other.yml`. |
| Removing the whole `.github/workflows` dir | **Not caught (known gap)** | See "cannot enforce" below. A test records the current behaviour. |
| Refused: oversize blob (6 MB file, limit 5 MB) | Pass | `(file data/big.bin is 6291456 bytes, over the 5242880 byte limit; put large files in storage)` |
| Refused: oversize push (limit set to 2 MB, 4 MB pushed) | Pass | `(push is 2098333 bytes, over the 2097152 byte limit)` |
| Refused: push options (`git push -o ci.skip`) | Pass | `(push options are not allowed)`. The upstream advertised `push-options`, so the client sent them. |
| Without `no-thin`: is it needed? | Yes | With the advertisement unchanged, a 1-byte edit to a 300 KB file comes as a 480-byte thin pack and `index-pack` fails with `pack has 2 unresolved deltas`. The proxy refuses it as not self-contained. |
| Stale `old` (two clones of one task) | Pass (by upstream) | A hand-made request with an outdated `old` passes the proxy's ancestry check. receive-pack refuses it: `ng refs/heads/muster/t1 incorrect old value provided`. |
| Never contact upstream on refusal | Pass | Every refusal test checks the upstream's receive-pack counter and refs before and after. |
| Temp data deleted | Pass | Every test checks the proxy temp dir is empty after the pushes. |

Every refused push also prints `remote: muster git-proxy: push refused: <reason>` from the side band.

### Numbers

| Measure | Value |
|---|---|
| 50 MB push (50 incompressible 1 MB files, 52.4 MB request body), direct to upstream, median of 5 | 4.68 s |
| Same through the proxy, median of 5 | 4.89 s |
| Overhead | **0.21 s (+4.5%)** |
| Pack inspection inside that (temp repo + index-pack + walk) | 0.26 s median, 52 MB |
| Pack inspection for a small push | 25 to 30 ms (mostly `git init` and process starts) |
| Policy-only refusal (bad ref, tag, delete, push option) | no inspection, under 1 ms in the proxy |
| Cost of `no-thin` | A 1-byte edit to a 300 KB file sends 300,623 bytes instead of 480: every changed file goes in full (zlib-compressed). |
| Fuzzing | `cargo fuzz` for 61 s, 3.3 million runs, no crash. Proptests: no-panic on raw and framed junk, roundtrip, truncation. |

Most of the 4.7 s is the client's `pack-objects` and the CGI upstream, which buffers the body. The
proxy also buffers the whole push before forwarding (in memory in the spike), so it adds one full
receive before the upstream sees the first byte. Inspection is a little longer than the overhead
because the direct path's own buffering overlaps with it.

### What the proxy can enforce without a repository

- The ref name, the task binding, deletes, tags, push options, signed pushes, one ref per push. These
  need only the commands, so the proxy refuses before reading the pack.
- Fast-forward for any push that brings new commits on top of the old tip. Moving the tip to a commit
  the server already has (backwards, or to `main`'s tip) cannot be shown. It is refused (safe side).
- That `old` is the current tip: the upstream does this atomically. The proxy does not need the ref list.
- Any change under `.github/workflows/` that adds or changes a file, or removes one file while others
  stay, in any pushed commit.
- Blob size of every new blob, with its real size, and the total push size.
- Self-contained packs only: a client that ignores `no-thin` is refused, not trusted.

### What it cannot enforce from the pack alone

1. **Removing the whole `workflows` dir.** The `workflows` entry disappears from the `.github` tree.
   The parent's `.github` tree is not in the pack, so there is nothing to compare. Effect: a task could
   remove a required CI check from its own branch. It cannot add code that runs.
2. **Pointing a path at an object the server already has.** A `.github/workflows` tree or a blob
   that already exists somewhere in the repository, for example from an old commit, is not in the pack.
   It looks unchanged. A crafted client could restore an old workflow tree on its branch. Normal `git`
   never does this by accident.
3. **Fast-forward to an existing commit** (see above): refused, which may block a legitimate "move my
   branch to main's tip". It is rare for a task branch.
4. **Shallow clients.** `shallow` lines are parsed and passed on. The proxy's ancestry walk is not
   affected (it only reads the pack), but this was not tested with a shallow worker clone.

The fix for 1 and 2 is the same, and it fits the spec: the proxy holds the installation token, so for
the boundary commits it can read the parent's `.github/workflows` tree id with one REST call (git trees
API) and compare. GitHub itself is the second layer: an installation token **without the `workflows`
permission** cannot push workflow file changes. **Not tested, needs GitHub.** For 3, the GitHub compare
API (`compare/{old}...{new}`, status `ahead`) can show a fast-forward without objects.

### Recommended design for crates/git-proxy

1. **Keep this shape:** a transparent smart-HTTP proxy, no repository, upload-pack streamed, receive-pack
   read in full then forwarded byte for byte. The Decided row stands; SP-6 supports it.
2. **Bind the task with a per-session token, not a path.** The worker's git remote is
   `http://127.0.0.1:<port>/<repo>.git` with a session token in the credential, checked by the broker
   (Caller identity, Security review change 1). The path here was a shortcut for the spike.
3. **Order of checks:** size cap while reading, then parse, then command policy (cheap, no pack),
   then pack inspection, then forward. Refuse with `report-status` `ng` lines over side-band-64k, as here.
4. **Advertise `no-thin`** on receive-pack. Accept the cost of full objects for changed files: a few
   hundred KB per push for code, and large files belong in storage anyway.
5. **Spool to a temp file, not memory**, and stream the forward from it. Cap the body (for example 100 MB)
   and the blob size (the storage limit from ADR-009). Past the cap, the spike drains and discards the rest
   so git can read the reason. In production, drain only up to a hard limit, then cut the connection.
6. **Inspect with `git index-pack` in a temp dir** for now (25 ms small, 0.26 s for 52 MB). Use the system
   `git` with `GIT_CONFIG_NOSYSTEM` and an empty global config. Later, `gix-pack` could do the same in process.
   That needs its own spike, since it is the security-critical path.
7. **Leave the `old` == tip check to GitHub** (receive-pack compare-and-swap). Do not fetch refs in the proxy.
8. **Close gaps 1 to 3 with the REST API** using the same installation token, only when the pack walk reaches
   a boundary. Mint tokens without `workflows`, as change 3 says.
9. **Keep the fuzz target** for `parse_push` and add one for the tree parser.
10. Refuse `push-cert` and any `Content-Encoding` on receive-pack (git never compresses push bodies).
    Pass `shallow` lines on. Allow the auth probe body (`0000`) through: it carries no commands.

### GitHub questions left (not tested, needs GitHub)

| Question | Why it matters |
|---|---|
| Does "Request user authorization (OAuth) during installation" give one sign-in plus install flow, and what callback does it hit for an already-installed App? | S-01: one flow for sign-in and install. |
| Sign-in (user-to-server) token: lifetime (8 h with expiring tokens?), refresh token lifetime, rotation on refresh, and what it can list (installations and repositories the user can reach). | S-03, and how often the broker must refresh. |
| `DELETE /installation/token`: does it accept the installation token itself as auth, and is the token dead at once for git over HTTPS as well as REST? | The revoke-when-task-ends row. |
| Does a token without `workflows` permission refuse a push that changes `.github/workflows/` (and a dir removal)? What does the git client print? | GitHub as the second layer behind gaps 1 and 2. |
| Branch protection or rulesets on a personal private repository on the free plan: available or not? | T-17: whether `main` has a backstop besides the proxy. |
| Does GitHub's receive-pack honour `no-thin` from a client and accept a non-thin pack forwarded unchanged? Does it advertise `push-options`? Does it gzip info/refs if asked? | The proxy relies on standard receive-pack behaviour; checked only against `git http-backend`. |
| What happens when the person removes the App or the repository in the middle of a task: error on the next push, on token mint, or a webhook? | Task failure handling. |
| Basic auth form for the installation token over git HTTPS (`x-access-token:<token>`). | The credential the proxy adds. |

### Not done

- Nothing was run against GitHub. No branch protection, no App, no sign-in, no token revoke.
- No timing for clone and fetch through the proxy: it is a plain stream with no inspection.
- No test with a shallow worker clone or a SHA-256 repository (the code handles 64-hex ids but this is untested).
