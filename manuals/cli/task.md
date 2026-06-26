---
title: "CLI: warren task"
status: current
version: 0.1.0
last_updated: 2026-06-26
last_verified: 2026-06-26
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/engine.rs
owner: "@rfluid"
tags: [manuals, cli, task]
---

# `warren task`

The task list — units of work, with state and per-task trust (flows F5, F10).
Tasks are internal work, so they run under the **auto** trust default; flip a
task to a checkpoint when you want it to gate.

> A task is a durable **record**, not a job — creating one runs nothing. For the
> full lifecycle (create-vs-run, states, the tackle gap) see
> [../guides/task-lifecycle.md](../guides/task-lifecycle.md).

## `task add <workspace> <title>`

```bash
warren task add work "Triage inbox" \
    --detail "from #general" \
    --source "sensor:discord#123456" \
    --checkpoint
```

| Flag | Default | Meaning |
|---|---|---|
| `--detail <s>` | `""` | Longer description. |
| `--source <s>` | `human` | Where it came from (`human`, `agent`, `sensor:…`). |
| `--checkpoint` | off | Mark require-approval (gates this task's actions). Omit → auto. |

## `task list <workspace>`

Newest first, paginated.

```bash
warren task list work
warren task list work --state open --limit 20 --offset 0
warren task list work --state open --state in_progress   # union of states
# tsk_01HX…     Open         [auto]       Triage inbox
# [1-20 of 57] — next: --offset 20
```

| Flag | Default | Meaning |
|---|---|---|
| `--state <s>` | all | Filter: `open` \| `in_progress` \| `done` \| `dropped`. Repeatable — pass multiple `--state` for the union; omit for all. |
| `--limit <n>` | `50` | Max rows (`0` = no limit). |
| `--offset <n>` | `0` | Rows to skip. |

Columns: id, state, trust (`auto` / `checkpoint`), title. A `[from-to of total]`
footer with a `--offset` hint prints when the page doesn't cover the full set.

## `task show <workspace> <id>`

Full task record as JSON (state, detail, source, trust, timestamps).

## `task state <workspace> <id> <state>`

Set state: `open` | `in_progress` | `done` | `dropped`.

```bash
warren task state work tsk_01HX… in_progress
```

## `task trust <workspace> <id> --auto | --checkpoint`

Toggle per-task trust (flow F10). Pass exactly one flag.

```bash
warren task trust work tsk_01HX… --checkpoint   # this task now gates
warren task trust work tsk_01HX… --auto         # back to auto
```

This is the per-task half of the two-class trust model. Outward comms are the
other class and **cannot** be toggled to silent send — see
[../guides/approval-workflow.md](../guides/approval-workflow.md).

## `task remove <workspace> <id>`

Permanently delete a task record. Irreversible — prefer `task state … dropped`
to keep the record for history; use `remove` only to purge.

```bash
warren task remove work tsk_01HX…
```

Reachable on every surface: the UI Tasks pane (the red **Delete** button on a
task card) and the MCP `task_delete` tool.

## Where tasks live

In the workspace's SQLite store, serialized to `state/tasks.json` on commit and
rebuilt on pull. Diffable and git-synced across devices.
