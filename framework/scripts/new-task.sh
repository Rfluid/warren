#!/usr/bin/env bash
# Create a new audit task scaffold.
# Usage: framework/scripts/new-task.sh "short task title"
# Env:   AGENT=<model id>  (defaults to "unknown")
set -euo pipefail

TITLE="${1:-}"
if [ -z "$TITLE" ]; then
  echo "Usage: $0 \"short task title\"" >&2
  exit 1
fi

# Walk up looking for .agent/
ROOT="$(pwd)"
while [ "$ROOT" != "/" ] && [ ! -d "$ROOT/.agent" ]; do
  ROOT="$(dirname "$ROOT")"
done
if [ ! -d "$ROOT/.agent" ]; then
  echo "ERROR: could not find .agent/ in any ancestor of $(pwd)" >&2
  exit 2
fi

DATE_DIR="$(date -u +%Y/%m)"
DATE_PREFIX="$(date -u +%Y-%m-%d)"
SLUG="$(echo "$TITLE" \
  | tr '[:upper:]' '[:lower:]' \
  | sed 's/[^a-z0-9]/-/g; s/--*/-/g; s/^-//; s/-$//')"

TASKS_DIR="$ROOT/.agent/audit/tasks/$DATE_DIR"
mkdir -p "$TASKS_DIR"

# Compute next NNN by counting today's existing task dirs
COUNT=$(find "$TASKS_DIR" -maxdepth 1 -type d -name "${DATE_PREFIX}-*" 2>/dev/null | wc -l | tr -d ' ')
NNN=$(printf "%03d" "$((COUNT + 1))")
ID="${DATE_PREFIX}-${NNN}-${SLUG}"
TASK_DIR="$TASKS_DIR/$ID"
mkdir -p "$TASK_DIR/artifacts"

NOW="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
AGENT="${AGENT:-unknown}"

cat > "$TASK_DIR/task.md" <<EOF
---
id: $ID
title: $TITLE
status: in_progress
agent: $AGENT
started: $NOW
ended: ~
inputs: []
outputs: []
related_skills: []
followups: []
tags: []
---

# Task: $TITLE

## Request
<paste the original request here>

## Context loaded
-
EOF

cat > "$TASK_DIR/plan.md" <<EOF
---
task_id: $ID
last_updated: $NOW
---

# Plan

## Approach
-

## Success criteria
-

## Risks
-
EOF

cat > "$TASK_DIR/steps.md" <<EOF
---
task_id: $ID
---

# Steps

<chronological log of decisions, dead ends, key actions>
EOF

cat > "$TASK_DIR/outcome.md" <<EOF
---
task_id: $ID
result: pending
ended: ~
---

# Outcome

## Result
<pending>

## What shipped
-

## What was learned
-

## Follow-ups
-
EOF

echo "$TASK_DIR"
