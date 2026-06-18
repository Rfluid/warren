---
title: "Guide: the task lifecycle"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-core/src/store.rs
  - path: crates/warren-ui/src/app/state.rs
  - path: crates/warren-types/src/lib.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [manuals, guide, task, lifecycle]
---

# The task lifecycle (F5)

Goal: know exactly what a task *is*, what creating one does (and doesn't) do,
and how it moves through its states.

## A task is a record, not a job

A task is a durable data record — `id`, `title`, `detail`, `source`, `state`,
`auto` (trust), `created_at`, `updated_at`. Nothing more. Creating a task **does
not** launch an agent, spawn a process, or schedule anything. It writes a row.

> The work of actually *doing* a task is not wired to the task yet. See
> [Tackling a task](#tackling-a-task-the-gap) below.

## Create ≠ run (the two controls that look alike)

In the desktop UI's **Tasks** pane there are two separate inputs. They are easy
to conflate; they do different things:

| Control | Method | What happens |
|---|---|---|
| **Add-task form** (title + detail) | `add_task` → `create_task` | Writes an `Open` task row. No prompt, no agent, no execution. |
| **Agent box** (a prompt field) | `run_agent` → `Engine::run` | Runs the workspace agent once: `claude -p "<prompt>"`, synchronous, prints output to the status bar. **Not attached to any task** — it neither creates nor updates one. |

So: a task has **no prompt**. The prompt box is the interactive agent runner
(flow F6, see [../cli/run-and-tick.md](../cli/run-and-tick.md)) sitting on the
same pane — fire-and-forget, unlinked from the task list.

## The states

```
                ┌──────────────┐
   create ─────▶│     Open     │
                └──────┬───────┘
                       │  (manual)
                ┌──────▼───────┐
                │  InProgress  │
                └──────┬───────┘
              (manual) │
          ┌────────────┴────────────┐
   ┌──────▼──────┐           ┌───────▼──────┐
   │    Done     │           │   Dropped    │   ← terminal *states*, not deletion
   └─────────────┘           └──────────────┘
```

| State | Meaning |
|---|---|
| `Open` | Proposed / not yet being worked. Birth state of every task. |
| `InProgress` | Being worked (by you or the agent). |
| `Done` | Finished. |
| `Dropped` | Abandoned / rejected. |

## Lifetime, start to finish

1. **Born** — `create_task` writes the row with `state = Open`,
   `auto = !checkpoint`, `source = "human"` (from the UI), timestamps stamped.
2. **Stored** — in the workspace SQLite store, exported to `state/tasks.json` on
   commit and git-synced as text. It survives app restarts and syncs across
   devices ([sync.md](sync.md)).
3. **Transitions** — `Open → InProgress → Done | Dropped`, **manual only**:
   - you, via the UI state buttons or `warren task state <ws> <id> <state>`
   - the agent, via the gated/auto `task.update` actuator
   - nothing advances a task automatically — no timer, no scheduler link, no GC.
4. **End** — there is **no delete**. The store has `upsert` / `get` / `list`
   only. `Done` and `Dropped` are terminal *states*; the row stays forever,
   git-tracked.

**Lifetime in one line:** a task lives permanently from creation, sitting in
whatever state you last set, until you (or the agent) move its state. It is a
tracked note, not a unit of execution.

## Trust on a task (F10)

A task carries `auto` (trust). Internal work for an `auto` task runs without a
gate; flip it to a checkpoint to make its internal actions queue for approval:

```bash
warren task trust work <id> --checkpoint   # … --auto to revert
```

Outward sends are the other trust class and **always** gate, regardless of the
task's setting — see [approval-workflow.md](approval-workflow.md).

## Tackling a task (the gap)

`docs/product/user-flows.md` F5 describes "tackle with warren" — point the agent
at a task and have it work it, closing the task and writing an audit entry on
completion. **That wiring does not exist in the code yet.** Today nothing
connects a task record to an agent run:

- creating a task never runs the agent;
- the agent box / `warren run` / `warren tick` run the agent but never read,
  update, or close a task.

To approximate it now: create the task for tracking, run the work yourself via
the agent box or `warren run "<what to do>"`, then mark the task `Done`
manually. Treat F5's automatic tackle-and-close as roadmap intent, not current
behavior.

## CLI quick reference

```bash
warren task add   work "Triage inbox" --detail "from #general" [--checkpoint]
warren task list  work
warren task show  work <id>
warren task state work <id> in_progress     # open | in_progress | done | dropped
warren task trust work <id> --auto | --checkpoint
```

Full command reference: [../cli/task.md](../cli/task.md).
