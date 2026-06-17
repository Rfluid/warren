#!/usr/bin/env bash
# Install the agent framework into a target repo.
# Usage: framework/install.sh /path/to/target-repo
# Idempotent: safe to re-run; never overwrites existing .agent/ content.
set -euo pipefail

TARGET="${1:-}"
if [ -z "$TARGET" ]; then
  echo "Usage: $0 /path/to/target-repo" >&2
  exit 1
fi
[ -d "$TARGET" ] || { echo "ERROR: $TARGET is not a directory" >&2; exit 2; }
TARGET="$(cd "$TARGET" && pwd)"
SOURCE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "Installing framework $(cat "$SOURCE_DIR/VERSION") from $SOURCE_DIR into $TARGET"

# 1. Copy framework/ itself (using rsync, preserves modes; safe rerun)
mkdir -p "$TARGET/framework"
if command -v rsync >/dev/null 2>&1; then
  rsync -a --delete \
    --exclude '.DS_Store' \
    --exclude '__pycache__' \
    "$SOURCE_DIR/" "$TARGET/framework/"
else
  cp -R "$SOURCE_DIR/." "$TARGET/framework/"
fi

# 2. Scaffold .agent/ if missing (don't clobber existing content)
mkdir -p \
  "$TARGET/.agent/skills" \
  "$TARGET/.agent/workflows" \
  "$TARGET/.agent/prompts" \
  "$TARGET/.agent/context" \
  "$TARGET/.agent/memory/facts" \
  "$TARGET/.agent/memory/patterns" \
  "$TARGET/.agent/memory/lessons" \
  "$TARGET/.agent/audit/tasks"

TODAY="$(date -u +%Y-%m-%d)"

# .gitkeeps for empty dirs
for d in skills workflows prompts memory/facts memory/patterns memory/lessons audit/tasks; do
  [ -e "$TARGET/.agent/$d/.gitkeep" ] || touch "$TARGET/.agent/$d/.gitkeep"
done

# Stub INDEXes if missing
if [ ! -f "$TARGET/.agent/memory/INDEX.md" ]; then
  cat > "$TARGET/.agent/memory/INDEX.md" <<EOF
---
title: Memory index
status: current
version: 0.1.0
last_updated: $TODAY
last_verified: $TODAY
source_refs: []
owner: "@"
tags: [memory, index]
---

# Memory index

_no entries yet_
EOF
fi

if [ ! -f "$TARGET/.agent/audit/INDEX.md" ]; then
  cat > "$TARGET/.agent/audit/INDEX.md" <<EOF
---
title: Audit index
status: current
version: 0.1.0
last_updated: $TODAY
last_verified: $TODAY
source_refs: []
owner: "@"
tags: [audit, index]
---

# Audit index

_no tasks yet_
EOF
fi

# Stub context files if missing
for ctx in repos conventions team glossary; do
  if [ ! -f "$TARGET/.agent/context/$ctx.md" ]; then
    cat > "$TARGET/.agent/context/$ctx.md" <<EOF
---
title: $ctx
status: draft
version: 0.1.0
last_updated: $TODAY
last_verified: $TODAY
source_refs: []
owner: "@"
tags: [context]
---

# $ctx

_To be populated. See \`framework/prompts/seed-context.md\` for guidance._
EOF
  fi
done

# 3. Entrypoint files (only create if missing)
[ -f "$TARGET/AGENTS.md" ] || cp "$SOURCE_DIR/templates/root-AGENTS.md" "$TARGET/AGENTS.md"
[ -f "$TARGET/CLAUDE.md" ] || cp "$SOURCE_DIR/templates/root-CLAUDE.md" "$TARGET/CLAUDE.md"
if [ ! -L "$TARGET/AGENT.md" ] && [ ! -f "$TARGET/AGENT.md" ]; then
  ( cd "$TARGET" && ln -s AGENTS.md AGENT.md )
fi

# 4. Symlink skills into .claude/skills so Claude Code auto-discovers them
mkdir -p "$TARGET/.claude"
if [ ! -e "$TARGET/.claude/skills" ]; then
  ( cd "$TARGET/.claude" && ln -s ../.agent/skills skills )
elif [ -L "$TARGET/.claude/skills" ]; then
  : # already symlinked, leave alone
else
  echo "WARNING: $TARGET/.claude/skills exists and is not a symlink — skipping"
fi

# 5. Make scripts executable
chmod +x "$TARGET/framework/install.sh" "$TARGET/framework/upgrade.sh" 2>/dev/null || true
find "$TARGET/framework/scripts" -type f \( -name '*.sh' -o -name '*.py' \) -exec chmod +x {} +
find "$TARGET/framework/migrations" -type f -name '*.sh' -exec chmod +x {} + 2>/dev/null || true

echo "Done. Framework $(cat "$SOURCE_DIR/VERSION") installed."
echo "Read $TARGET/AGENTS.md to get started."
