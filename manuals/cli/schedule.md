---
title: "CLI: warren schedule"
status: current
version: 0.3.0
last_updated: 2026-06-26
last_verified: 2026-06-26
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/scheduler.rs
owner: "@rfluid"
tags: [manuals, cli, schedule]
---

# `warren schedule`

Cron-like schedules that run a **workflow** inside a workspace (flow F7). A
schedule references a workflow by id (the workflow holds the prompt + agent
flags — see [workflow.md](workflow.md)) and carries a **spec** (when it's due).
Schedules don't run themselves — `warren tick` fires the due ones (see
[run-and-tick.md](run-and-tick.md)).

## `schedule add <workspace> <name> <workflow_id>`

Pass a standard five-field cron expression with `--cron`. Warren evaluates
schedules in UTC.

```bash
# first create the workflow, then schedule it
warren workflow add work nightly-deps "run the dependency update"
warren schedule add work nightly-deps wf_01HX... --cron "0 3 * * *"
```

| Flag | Meaning |
|---|---|
| `--cron <EXPR>` | Five-field cron expression: minute hour day-of-month month day-of-week, UTC. |
| `--agent <ID>` | Agent backend that runs this schedule. Overrides the workflow's choice; omit to inherit it (then the workspace's). See [agent.md](agent.md). |
| `--wake` | Wake the machine from **suspend** for this run. Needs `warren timer wake-sync` (sudo) to arm the RTC alarm. See [scheduling.md](../guides/scheduling.md#keep-the-machine-on). |

Examples: `*/30 * * * *` fires every 30 minutes; `0 3 * * *` fires daily at
03:00 UTC.

`<name>` labels the schedule (and names the spawned agent session).
`<workflow_id>` must be an existing workflow; adding a schedule that points at a
missing workflow is rejected. The agent that runs is resolved schedule →
workflow → workspace.

## `schedule list <workspace>`

```bash
warren schedule list work
# sch_01HX...  nightly-deps  0 3 * * * enabled=true wake=true workflow=wf_01HX... agent=(workflow)
```

Columns: id, name, spec, enabled, wake, workflow, agent.

## `schedule wake <workspace> <id> <on|off>`

Toggle the wake-from-suspend flag on an existing schedule, then re-run
`warren timer wake-sync` (sudo) to apply it.

```bash
warren schedule wake work sch_01HX… on
```

## `schedule remove <workspace> <id>`

```bash
warren schedule remove work sch_01HX…
```

## Running them

```bash
warren tick work        # fire every schedule that is due now
```

A tick runs each due schedule's workflow as the agent's prompt. The agent's
actions follow the normal trust model: internal work auto-commits; outward steps
land in the approval queue. Wire `warren tick` to a cron job or systemd-timer
**you own** for unattended runs — Warren has no daemon. See
[run-and-tick.md](run-and-tick.md) and
[../guides/scheduling.md](../guides/scheduling.md).
