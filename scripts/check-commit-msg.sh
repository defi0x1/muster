#!/usr/bin/env bash
# Checks a commit message (or pull request title) against docs/engineering/ci_cd/commit-style.md.
# Usage: check-commit-msg.sh <file>     (git commit-msg hook passes the message file)
#        check-commit-msg.sh -          (read from stdin)
set -euo pipefail

src=${1:--}
msg=$(if [ "$src" = "-" ]; then cat; else cat "$src"; fi | grep -v '^#' || true)
subject=$(printf '%s\n' "$msg" | sed -n '1p')
body=$(printf '%s\n' "$msg" | sed '1d')
fail=0
err() { echo "commit style: $1" >&2; fail=1; }

# Git's own merge and revert subjects are left alone.
case "$subject" in "Merge "*|"Revert \""*) exit 0 ;; esac

[ -n "$subject" ] || err "empty subject"
[ "${#subject}" -le 72 ] || err "subject is ${#subject} characters, limit is 72"
case "$subject" in *.) err "subject ends with a period" ;; esac
if printf '%s' "$subject" | grep -Eq '^[a-z][a-z0-9-]*(\([a-z0-9-]+\))?: [A-Z]'; then
  err "subject starts with a capital letter after the prefix"
fi

if printf '%s\n' "$msg" | grep -Eiq 'co-authored-by|generated with|noreply@anthropic\.com|\bclaude\b'; then
  err "tool signature or Claude mention (Co-Authored-By, Generated with, Claude)"
fi
if printf '%s\n' "$msg" | grep -Eq '\bAI\b'; then
  err "mentions AI"
fi
if printf '%s\n' "$msg" | grep -Eiq '\b(comprehensive|robust|seamless(ly)?|leverag(e|es|ed|ing)|enhanc(e|es|ed|ing)|streamlin(e|es|ed|ing)|ensur(e|es|ed|ing)|utiliz(e|es|ed|ing))\b'; then
  err "banned word (comprehensive, robust, seamless, leverage, enhance, streamline, ensure, utilize)"
fi
if printf '%s\n' "$msg" | perl -CS -ne 'exit 1 if /[\x{2014}\p{Extended_Pictographic}]/' ; then :; else
  err "emoji or em dash"
fi
if printf '%s\n' "$body" | grep -Eq '^[[:space:]]*([-*+]|[0-9]+[.)])[[:space:]]'; then
  err "body is a bullet list; write one or two plain sentences"
fi

if [ "$fail" -ne 0 ]; then
  echo "see docs/engineering/ci_cd/commit-style.md" >&2
  exit 1
fi
