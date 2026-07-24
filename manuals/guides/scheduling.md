---
title: "Guide: scheduling agent work"
status: current
version: 0.3.0
last_updated: 2026-06-29
last_verified: 2026-06-29
source_refs:
  - path: crates/warren-core/src/scheduler.rs
  - path: crates/warren-core/src/runner.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-ui/src/app.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [manuals, guide, schedule]
---

# Scheduling agent work (F7)

Goal: have Warren run recurring agent tasks in a workspace — nightly dependency
updates, periodic issue triage — and understand how they actually fire.

## Workflows and schedules

The unit of work is a **workflow**: a named, reusable agent prompt you can run
any time (see [the workflow CLI](../cli/workflow.md)). A **schedule** pairs a
workflow with a **spec** (when it's due) — it's a workflow plus a clock.

```bash
# 1. create the workflow once
warren workflow add work nightly-deps "run the dependency update"
warren workflow add work triage       "triage new issues"

# 2. schedule it (reference the workflow by id)
warren schedule add work nightly-deps wf_01HX... --cron "0 3 * * *"
warren schedule add work triage       wf_02HX... --cron "*/30 * * * *"
```

- `--cron EXPR` is a standard five-field cron expression evaluated in **UTC**.
- `*/30 * * * *` fires every 30 minutes; `0 3 * * *` fires daily at 03:00 UTC.
- `--wake` wakes the machine from suspend so the run fires on time (see
  [Keep the machine on](#keep-the-machine-on)).
- List / remove: `warren schedule list work`, `warren schedule remove work <id>`.
- Run a workflow off-schedule any time: `warren workflow run work <id>`.

### From the desktop UI — no cron syntax needed

The Schedules pane has a **frequency builder** so you don't have to know cron:
pick `Every N min` / `Hourly` / `Daily` / `Weekly` / `Monthly` and set the
hour/minute (or weekday) with `−`/`+` steppers. It shows a plain-English summary
("Every day at 09:30 UTC") and a preview of the next few real fire times before
you save. `Custom` mode exposes the raw cron field for power users. The
wake-from-suspend flag is editable on each existing schedule row (the
`Wake: on/off` button) — after toggling it, run `warren timer wake-sync` (sudo)
to (re)arm the RTC alarm.

## How it fires — `tick`

Warren has **no background daemon**. Schedules fire only when you tick the
workspace:

```bash
warren tick work        # runs every schedule that is due now
warren tick             # tick *every* workspace (what the timer uses)
```

A tick runs the workspace agent (cwd = the workspace folder, so it loads the
`.agent/` contract) with the due schedule's command as the prompt. The run is
launched as a detached, resumable tmux session and logged to `.agent/audit/runs/`.

## Unattended runs — the systemd user timer

`warren timer install` writes a systemd **user** timer that calls `warren tick`
every minute, covering all workspaces:

```bash
warren timer install                 # tick every 60s
warren timer install --interval 30   # tick every 30s
warren timer status                  # next fire time
warren timer uninstall               # remove it
```

(Or wire `tick` to your own cron — `*/15 * * * * warren tick` — Warren doesn't
care who calls it.)

### Run while logged out

A user timer normally dies when you log out. To keep it firing while logged out
(screen locked, no active session), enable **linger**:

```bash
warren timer install --linger        # runs `loginctl enable-linger <you>`
```

Linger keeps your user's systemd manager alive at boot with no session, so ticks
keep firing. Self-linger needs no root. Note: the agent (`claude`) must find its
credentials without your interactive shell — they live in `~/.claude`, which the
lingering manager can read; just make sure any API-key env vars are in `~/.claude`
config (or baked into the timer's environment), not only your shell rc.

## Keep the machine on

A timer can only fire while the computer is **running**. For schedules that must
survive the machine going to sleep, mark them `--wake` and arm the RTC alarm:

```bash
warren schedule add work nightly-deps wf_01HX... --cron "0 3 * * *" --wake
warren timer wake-sync               # (sudo) build the RTC-wake system timer
```

`wake-sync` gathers every enabled `--wake` schedule across all workspaces and
installs one `warren-wake.timer` (a **system** unit, `WakeSystem=true`) that
programs the hardware RTC to wake the box just before each due time. The user
tick then catches the now-due schedule and launches it. Toggle an existing
schedule with `warren schedule wake work <id> on|off`, then re-run `wake-sync`.

> **Suspend only.** RTC wake brings the machine back from **sleep/suspend**, not
> from a full power-off — a powered-off box can only be woken by a BIOS RTC alarm
> or Wake-on-LAN from another device. Programming the RTC needs root, so
> `wake-sync` shells out to `sudo`; this is the one part of Warren that isn't
> purely user-level.

## What a scheduled run is allowed to do

Exactly what the trust model permits ([approval-workflow.md](approval-workflow.md)):
internal work (commits, task edits, memory) auto-fires; any outward step the
agent proposes lands in the approval queue for your edit-and-approve. A schedule
can't bypass the gate.

## Reshape conversationally

You don't have to use the CLI/UI — you can tell the workspace agent to change
schedules ("run issue triage at 7am", "stop the nightly dep update") via
[`warren run`](../cli/run-and-tick.md). Treat that as a convenience over the same
underlying schedule operations.
