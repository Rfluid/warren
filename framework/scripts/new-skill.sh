#!/usr/bin/env bash
# Scaffold a new skill.
# Usage: framework/scripts/new-skill.sh <skill-name>
set -euo pipefail

NAME="${1:-}"
[ -n "$NAME" ] || { echo "Usage: $0 <skill-name>" >&2; exit 1; }

# Walk up looking for .agent/
ROOT="$(pwd)"
while [ "$ROOT" != "/" ] && [ ! -d "$ROOT/.agent" ]; do
  ROOT="$(dirname "$ROOT")"
done
[ -d "$ROOT/.agent" ] || { echo "ERROR: no .agent/ found" >&2; exit 2; }

SKILL_DIR="$ROOT/.agent/skills/$NAME"
if [ -e "$SKILL_DIR" ]; then
  echo "ERROR: $SKILL_DIR already exists" >&2
  exit 3
fi
mkdir -p "$SKILL_DIR"
TODAY="$(date -u +%Y-%m-%d)"

cat > "$SKILL_DIR/SKILL.md" <<EOF
---
name: $NAME
title: $NAME
status: draft
version: 0.1.0
last_updated: $TODAY
last_verified: $TODAY
source_refs: []
owner: "@"
tags: [skill]
description: <one-line description used by Claude Code to decide when to load this skill>
---

# $NAME

## When to use
<trigger conditions>

## Inputs
<what context, files, or arguments the skill expects>

## Steps
1.
2.
3.

## Outputs
<what the skill produces>

## Failure modes
<known things that can go wrong>
EOF

echo "$SKILL_DIR/SKILL.md"
