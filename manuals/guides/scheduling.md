---
title: "Guide: scheduling agent work"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/scheduler.rs
  - path: crates/warren-core/src/runner.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [manuals, guide, schedule]
---

# Scheduling agent work (F7)

Goal: have Warren run recurring agent tasks in a workspace — nightly dependency
updates, periodic issue triage — and understand how they actually fire.

## Add a schedule

A schedule pairs a **command** (the prompt the agent receives) with a **spec**
(when it's due).

```bash
warren schedule add work nightly-deps "run the dependency update" --daily-at 03:00
warren schedule add work triage       "triage new issues"         --every-minutes 30
```

- `--daily-at HH:MM` is **UTC**.
- `--every-minutes N` fires every N minutes.
- List / remove: `warren schedule list work`, `warren schedule remove work <id>`.

## How it fires — `tick`

Warren has **no background daemon**. Schedules fire only when you tick the
workspace:

```bash
warren tick work        # runs every schedule that is due now
```

A tick runs the workspace agent (cwd = the workspace folder, so it loads the
`.agent/` contract) with the due schedule's command as the prompt. The run is
logged to `.agent/audit/runs/`.

## Unattended runs

Wire `tick` to a scheduler **you own** — cron or a systemd-timer:

```cron
# tick the work workspace every 15 minutes
*/15 * * * * /home/me/.local/bin/warren tick work >> ~/warren-tick.log 2>&1
```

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
