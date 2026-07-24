---
title: "CLI: warren sync"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/sync.rs
  - path: crates/warren-core/src/store.rs
owner: "@rfluid"
tags: [manuals, cli, sync, git]
---

# `warren sync`

Git is Warren's sync transport (flow F8). Durable state lives in SQLite but is
**committed as text** (`state/*.json`) so it diffs and merges; the working `.db`
is rebuilt locally on pull. All four subcommands act on one workspace.

## `sync commit <workspace> [--message <s>]`

Export durable tables to text **first**, then commit everything.

```bash
warren sync commit work --message "chore: warren snapshot"
```

Prints `committed` or `nothing to commit`. Default message:
`chore: warren snapshot`.

## `sync push <workspace>`

Push to the workspace's configured remote (set at `workspace add --remote`, or
later with `git remote`).

```bash
warren sync push work
```

## `sync pull <workspace>`

Pull (rebasing) and **rebuild the working DB** from the text state.

```bash
warren sync pull work       # "pulled + rebuilt working db"
```

On a merge conflict the pull halts and surfaces the path — resolve it in your
editor (or with your agent), then re-run. No silent last-write-wins.

## `sync status <workspace>`

Prints the workspace's git status (dirty files, ahead/behind).

```bash
warren sync status work
```

## What's synced vs not

| Synced (in git) | Not synced |
|---|---|
| `state/*.json` (tasks, approvals, schedules, cursors, config) | `.warren/` working DB (rebuildable) |
| `.agent/audit/`, `.agent/memory/` (MD) | `.warren/index/` recall index (ephemeral) |
| agent entrypoints, `.gitignore` | `credentials/` (secrets never enter git) |
| outbox (`state/outbox.jsonl`) | the machine registry (`$WARREN_HOME/registry.json`) |

The design also calls for **automatic** commit/push/pull (on milestones + idle
debounce, default-on, toggleable). The CLI exposes the manual one-shot
operations above; the automatic cadence is driven by the engine/UI. See
[../guides/sync.md](../guides/sync.md) and
[`docs/engineering/data-model.md`](../../docs/engineering/data-model.md).
