# Setup: GitHub (morning steps) and Alpha with the fake forge

Two ways to run the broker:

- **Fake forge** (the default, no GitHub): pull requests go to a bare repository inside the broker.
- **GitHub** (`--github`): your own private GitHub App on one test repository. This half was built
  against a fake GitHub only. The checks in step 5 are the SP-6 GitHub questions; write the
  answers into `docs/projects/alpha-local/spikes/sp-6-github-and-git-proxy/README.md`.

Build once: `cargo build --release -p muster` (the binary is `target/release/muster`).
The broker keeps its data in `~/.muster/broker/` (`--data <dir>` to change it).

## Morning: connect GitHub

Do these in order. Use a throwaway private repository you own, with a `main` branch and at
least one commit (create it on github.com yourself; Muster never creates repositories).

### 1. Run the broker

```sh
target/release/muster broker
```

It listens on `http://127.0.0.1:7777` only, with the fake forge for now.

### 2. Create the GitHub App (one click)

1. Open <http://127.0.0.1:7777/setup/github> and press **Create the GitHub App**.
2. GitHub shows a filled-in "Create GitHub App" page named `Muster <random>`, on your personal
   account. Check the permissions: Contents read and write, Pull requests read and write,
   Metadata read. No Workflows. No webhook. "Request user authorization (OAuth) during
   installation" is on. Press **Create GitHub App**.
3. GitHub sends you back to `/setup/github/callback`. The broker writes
   `~/.muster/broker/github-app.json` and the private key `~/.muster/broker/github-app.pem`
   (both mode 0600). Check: `ls -l ~/.muster/broker/github-app.*`.

If the page says "Not started here", the `state` did not come back: open `/setup/github` again.

### 3. Restart with GitHub

Stop the broker (Ctrl-C), then:

```sh
target/release/muster broker --github
```

### 4. Sign in and install on one repository (one flow)

1. Open <http://127.0.0.1:7777> and sign in. With no installation yet, the broker sends you to
   the App's install page.
2. Choose **Only select repositories**, pick the test repository, press **Install & Authorize**.
3. GitHub should send you to `/api/auth/github/callback?code=...&installation_id=...&setup_action=install&state=...`.
   You land on the website, signed in, with the repository shown. The broker saves the
   installation in `~/.muster/broker/github-installation.json`.

### 5. Verify, in this order

**5.1 User authorization during install works in one flow.** Step 4 ended signed in, in one pass,
without a second GitHub page. Write down:
- whether GitHub kept `state` on the redirect after installing (if not, the website shows
  "This sign-in was not started here" and the audit log has `auth.refused` with rule `auth.state`;
  press Sign in again: now the App is installed, so the broker uses the normal user-authorization
  page, which keeps `state`);
- what callback an already-installed App hits (sign out by clearing the cookie, sign in again).

For 5.2 and 5.3 you need an installation token outside the broker. Paste this into a terminal
(it reads the files the broker wrote; `jq` ships with macOS):

```sh
D=~/.muster/broker
APP_ID=$(jq -r .app_id $D/github-app.json)
INST=$(jq -r .id $D/github-installation.json)
REPO=$(jq -r .repository $D/github-installation.json)          # owner/name
b64url() { openssl base64 -A | tr '+/' '-_' | tr -d '='; }
now=$(date +%s)
H=$(printf '{"alg":"RS256","typ":"JWT"}' | b64url)
P=$(printf '{"iat":%d,"exp":%d,"iss":"%s"}' $((now-60)) $((now+540)) "$APP_ID" | b64url)
S=$(printf '%s.%s' "$H" "$P" | openssl dgst -sha256 -sign $D/github-app.pem | b64url)
JWT="$H.$P.$S"
TOKEN=$(curl -s -X POST https://api.github.com/app/installations/$INST/access_tokens \
  -H "Authorization: Bearer $JWT" -H "Accept: application/vnd.github+json" \
  -d "{\"repositories\":[\"${REPO#*/}\"],\"permissions\":{\"contents\":\"write\",\"pull_requests\":\"write\",\"metadata\":\"read\"}}" \
  | jq -r .token)
echo "${TOKEN:0:8}..."     # starts with ghs_
```

This is the same request the broker makes for every task (no `workflows` permission).

**5.2 `DELETE /installation/token` with the token itself.**

```sh
git ls-remote "https://x-access-token:$TOKEN@github.com/$REPO.git" | head -1    # works
curl -s -o /dev/null -w '%{http_code}\n' -X DELETE https://api.github.com/installation/token \
  -H "Authorization: Bearer $TOKEN" -H "Accept: application/vnd.github+json"   # expect 204
curl -s -o /dev/null -w '%{http_code}\n' https://api.github.com/installation/repositories \
  -H "Authorization: Bearer $TOKEN"                                             # expect 401
git ls-remote "https://x-access-token:$TOKEN@github.com/$REPO.git"             # expect auth failure
```

Pass: 204, then REST and Git over HTTPS both refuse the token at once. The broker makes the same
call when a task ends; its log says `installation token revoked` (or `token revoke refused` with
the status).

**5.3 A no-workflows token refuses a workflow push.** Mint a fresh `TOKEN` (rerun the block
above), then push straight to GitHub, not through the proxy (the proxy refuses this first):

```sh
git clone -q "https://x-access-token:$TOKEN@github.com/$REPO.git" /tmp/wf && cd /tmp/wf
git checkout -q -b muster/wf-test
mkdir -p .github/workflows && printf 'on: push\njobs: {}\n' > .github/workflows/x.yml
git add . && git commit -qm "workflow test" && git push origin HEAD                # expect refused
```

Pass: GitHub refuses with a message about the `workflows` permission. Copy what git printed.
If the repository already has workflows on `main`, also try a commit that removes the whole
`.github/workflows` directory (the proxy's known gap 1) and write down what GitHub does. Delete
the branch afterwards if it got through, and `rm -rf /tmp/wf`.

**5.4 GitHub accepts the unchanged non-thin pack.** Run a real task through the proxy:

1. In a terminal, in an empty folder: `target/release/muster worker`; confirm the pairing code
   on the website.
2. Ask the communicator for a small change in the test repository (or type into the agent in
   the worker tab for an own session). When the agent is done, the worker pushes
   `muster/<task>` through `http://127.0.0.1:7777/git/<secret>/repo.git`.
3. Pass: the push succeeds (audit `git.push.allowed`), a pull request opens on GitHub from
   `muster/<task>` into `main`, with the handoff block in the description and the `muster`
   label. A second, small edit to a large file pushed by the same task also succeeds.
4. Merge it on github.com (with GitHub, `POST /api/tasks/{id}/merge` does not merge; the
   task stays Ready because Alpha has no webhook). When the session ends, the broker revokes
   the task's token and the task's Git address stops working (audit `git.secret.end`).

## Alpha without GitHub: the fake forge

```sh
target/release/muster broker --fake-forge ~/code/some-repo   # or with no path: an empty repo
```

- The first run copies the repository (bare, all branches; `main` is created from its current
  branch if it has none) to `~/.muster/broker/fake-forge/repo.git`. Later runs reuse that copy
  and ignore the path. To start over, stop the broker and delete `~/.muster/broker/fake-forge/`.
- `muster broker` with no flag also uses the fake forge.
- Sign in on the website signs in a local user; the repository shows as `local/<name>`.
- Workers clone and push through the Git proxy exactly as with GitHub. The fake forge serves the
  repository inside the broker behind a random credential only the proxy holds.
- After a push the task is Ready with a pull request; its link is `/forge/pulls/<n>`. **Merge**
  on the task merges `muster/<task>` into `main` of the bare repository (a merge commit).
- Look at the result: `git -C ~/.muster/broker/fake-forge/repo.git log --oneline main`, or
  `git clone ~/.muster/broker/fake-forge/repo.git /tmp/look`.
- Every push decision is in the audit log (`git.push.allowed` / `git.push.refused`, with the rule).
