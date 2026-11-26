# Commit style

Goal: the history reads like the owner wrote it. No AI trailers, no AI voice. Claude never appears as author, co-author, or in the contributor list.

## Where this comes from
Analysis of the owner's own commits (author defi0x1) across 15 of their public and private repos, 198 commits, 2020 to 2026. Of those, 185 carry no AI trailer. Numbers for those 185:
- Subject length: median 29 characters, mean 30, max 78. Before 2025: median 21.
- Ends with a period: 0%. Emoji: 0%. Has a body: 6%.
- First word: add (33%), update (23%), fix (9%), then docs, change, init, remove.
- Prefix: the recent repos (2026) use a plain `verb: thing` form, not strict Conventional Commits: `add: onchain transaction validation`, `update: rename project to riffle`, `fix: record real amounts from confirmed events`, `docs: link the sibling tools`. Scopes like `feat(iterm2):` appear only in tooling repos.
- Case: 76% start lowercase. Older repos (2022) used `UPDATE:` and `FIX:` in capitals; the recent ones do not.
- Squash merges add the PR number: `replace f64 scaling with integers (#5)`.
- First commit of a new tool: `name: what it is`, for example `burrow: disposable git worktree sandbox for coding agents`.

## Rules
1. One line. No body unless the why is not obvious from the diff; then one or two plain sentences, no bullet lists.
2. Format: `verb: what changed`, lowercase, no trailing period. Verbs in this order of preference: add, update, fix, remove, change, docs, chore, test, ci. Use `feat` and `refactor` only when it reads naturally.
3. Aim for 20 to 50 characters. Hard limit 72.
4. Say what changed in plain words, the way you would say it out loud. Name the thing: `add: worker enrollment token`, `fix: lease not renewed after sleep`.
5. Small commits. One thing per commit. Do not batch unrelated edits.
6. Squash-merged pull requests keep the same style and end with ` (#N)`.
7. First commit of a crate or tool may use `name: what it is`.
8. Not every commit needs a scope. Use one only when it removes ambiguity, such as `fix(worker): ...`.

## Never
- `Co-Authored-By`, `Generated with`, `Claude`, `AI`, `🤖`, or any tool signature, in a commit or a pull request description.
- Emoji. Em dashes. Words like comprehensive, robust, seamless, leverage, enhance, streamline, ensure, utilize.
- Past tense (`added`, `updated`) or a full sentence with a subject (`This commit adds ...`).
- Bullet-point bodies that list every file.
- A trailing period.

## Good, in this owner's voice
```
add: worker enrollment token
add: one time token check
fix: lease not renewed after sleep
fix: tests never registered
update: rename project to muster
update: readme
remove: unused retry helper
docs: describe the lease spike
test: sleep and wake fault
ci: run cargo deny
chore: pin toolchain
```

## Bad
```
feat(worker): implement comprehensive enrollment flow with robust token validation 🤖
Added the worker enrollment token flow.
Fix: Resolve issue where leases are not renewed.
```

## Identity and tooling (enforced, not just advice)
- Author and committer are the owner. Use the owner's existing global git identity. Do not write the email into any repo file. Never set an AI identity.
- GitHub builds the contributor list from commit authors and `Co-Authored-By` trailers, so both must be clean. Check with `git log --format='%an%n%cn%n%b' | sort -u` and `gh api repos/OWNER/REPO/contributors`.
- Project `.claude/settings.json` turns off Claude's own commit and pull request attribution. Verify the current key name in the Claude Code settings documentation (it is `attribution` with empty `commit` and `pr` strings in current versions; older versions used `includeCoAuthoredBy: false`). Do not assume.
- A `commit-msg` hook (installed by a setup script, and repeated as a CI check on pull requests) rejects: the trailers and words above, a subject over 72 characters, a trailing period, emoji, a subject that starts with a capital letter after the prefix, and a body that is a bullet list.
- Pull request titles follow the same style. Pull request descriptions are short and plain, with no tool signature.
