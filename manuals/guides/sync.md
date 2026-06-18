---
title: "Guide: sync (git as transport)"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/sync.rs
  - path: crates/warren-core/src/store.rs
  - path: docs/engineering/data-model.md
owner: "@rfluid"
tags: [manuals, guide, sync, git]
---

# Sync — git as the transport (F8)

Goal: keep a workspace's durable state synced across devices, with clean diffs
and no surprise clobbers.

## The idea

Each workspace is a folder + a git remote. Durable state lives in SQLite but is
**committed as text** (`state/*.json`) so git history stays human-readable and
mergeable; the working `.db` is rebuilt locally on pull. Git *is* the sync
transport — there's no separate sync server.

## Manual operations

```bash
warren sync status work                       # what's dirty / ahead / behind
warren sync commit work --message "chore: snapshot"   # export-to-text, then commit
warren sync push   work                       # push to the remote
warren sync pull   work                       # pull --rebase, then rebuild the .db
```

`commit` always exports the durable tables to text **first**, so a commit never
captures a stale snapshot. `pull` rebuilds the working DB from the pulled text.

## Automatic cadence (by design)

The product runs sync automatically (default-on, toggleable):

- **auto-commit** on milestones (task created/closed, approval resolved, outward
  send fired, config/memory change) + a debounced 10s-idle catch-all
- **auto-push** after each commit (~30s debounce to batch bursts)
- **auto-pull** on app start, on window focus, and a ~60s poll

The CLI exposes the manual one-shot operations above; the automatic cadence is
driven by the engine/UI.

## Conflicts

Auto-pull **halts on conflict and surfaces the path** — no last-write-wins
clobber. Resolve it in your editor (or ask the workspace agent to), then re-run
the pull. Because state is text, conflicts are normal mergeable diffs.

## What syncs

| In git (durable) | Not in git |
|---|---|
| `state/*.json` (tasks, approvals, schedules, cursors, config), `state/outbox.jsonl` | `.warren/` working DB (rebuildable) |
| `.agent/audit/`, `.agent/memory/` (MD) | `.warren/index/` recall index (ephemeral) |
| agent entrypoints, `.gitignore` | `credentials/` (secrets never enter git) |

The machine registry (`$WARREN_HOME/registry.json`) is machine-local and is
**not** synced — it records which local folders are workspaces.

Detail: [`docs/engineering/data-model.md`](../../docs/engineering/data-model.md).
