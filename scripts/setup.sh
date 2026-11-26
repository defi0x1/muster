#!/usr/bin/env bash
# One-time setup after cloning: installs the commit-msg hook.
set -euo pipefail
root=$(git rev-parse --show-toplevel)
hook="$root/.git/hooks/commit-msg"
cat > "$hook" <<'HOOK'
#!/usr/bin/env bash
exec "$(git rev-parse --show-toplevel)/scripts/check-commit-msg.sh" "$1"
HOOK
chmod +x "$hook"
echo "installed $hook"
