---
title: "CLI: warren schedule"
status: current
version: 0.1.0
last_updated: 2026-06-20
last_verified: 2026-06-20
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/scheduler.rs
owner: "@rfluid"
tags: [manuals, cli, schedule]
---

# `warren schedule`

Cron-like schedules that run agent work inside a workspace (flow F7). A schedule
holds a **command** (the prompt handed to the agent) and a **spec** (when it's
due). Schedules don't run themselves — `warren tick` fires the due ones (see
[run-and-tick.md](run-and-tick.md)).

## `schedule add <workspace> <name> <command>`

Pass exactly one of `--every-minutes` or `--daily-at`.

```bash
warren schedule add work nightly-deps "run the dependency update" --daily-at 03:00
warren schedule add work triage "triage new issues" --every-minutes 30
```

| Flag | Meaning |
|---|---|
| `--every-minutes <N>` | Fire every N minutes. |
| `--daily-at <HH:MM>` | Fire once a day at HH:MM (**UTC**). |
| `--arg <FLAG>` | Extra CLI flag for the agent binary; repeatable. |
| `--wake` | Wake the machine from **suspend** for this run. Needs `warren timer wake-sync` (sudo) to arm the RTC alarm. See [scheduling.md](../guides/scheduling.md#keep-the-machine-on). |

`<command>` is the prompt the agent receives when the schedule is due.

## `schedule list <workspace>`

```bash
warren schedule list work
# sch_01HX…  nightly-deps  DailyAt { hour: 3, minute: 0 } enabled=true wake=true cmd="run the dependency update" args=[]
```

Columns: id, name, spec, enabled, wake, command, args.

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

A tick runs the workspace agent with the schedule's command as its prompt. The
agent's actions follow the normal trust model: internal work auto-commits;
outward steps land in the approval queue. Wire `warren tick` to a cron job or
systemd-timer **you own** for unattended runs — Warren has no daemon. See
[run-and-tick.md](run-and-tick.md) and
[../guides/scheduling.md](../guides/scheduling.md).
