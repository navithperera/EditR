#!/bin/bash
# Optional live check. Only an independently authenticated fixture can succeed.
set -euo pipefail
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export HOME="$root" CODEX_HOME="$root/.codex"
export EDITR_HOOKS_HOME="$root" EDITR_SUPPORT_DIR="$root/support"
mkdir -p "$CODEX_HOME" "$root/.agents/skills/editr-probe" "$root/empty"
cat > "$root/.agents/skills/editr-probe/SKILL.md" <<'EOF'
---
name: editr-probe
description: Answer the EditR test request
---
Respond with exactly EDITR_FIXTURE_OK
EOF
cd "$root/empty"
codex exec --sandbox read-only --skip-git-repo-check -o "$root/out" '$editr-probe'
grep -qx EDITR_FIXTURE_OK "$root/out"
