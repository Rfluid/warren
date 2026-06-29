---
id: cron-ux-builder-no-external-lib
type: fact
title: Cron UX = in-app builder + cron-crate preview, no external cron lib
status: current
version: 0.1.0
last_updated: 2026-06-29
last_verified: 2026-06-29
discovered: 2026-06-29
source_task: 2026-06-29-001-ui-edit-schedule-wake-cron-builder
source_refs:
  - path: crates/warren-ui/src/app/state.rs
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-core/src/scheduler.rs
owner: "@rfluid"
confidence: high
tags: [ui, schedule, cron]
---

# Cron UX = in-app builder + cron-crate preview, no external cron lib

## What
Non-experts configure schedules via a `CronBuilder` (state.rs): frequency modes
(Minutes/Hourly/Daily/Weekly/Monthly/Custom) + steppers/weekday toggles render
to a 5-field cron string (`to_cron`) and plain English (`describe`). The form
previews real fire times via `scheduler::upcoming_labels` (the existing `cron`
crate — the same evaluator that schedules). `Custom` mode keeps the raw field.
Deliberately **no** external cron-helper crate (`english-to-cron`,
`cron-descriptor`, `cronspeak` are all 0.1.x).

## Why it matters
The builder model already knows the cadence, so English is derived directly (no
parse-back), and next-runs preview is authoritative (same crate as the
scheduler). Adds zero dependency surface. A young describe/parse lib would be
less reliable and another pin to babysit.

## How to apply
Extending schedule editing (e.g. an edit form, or a new surface): reuse
`CronBuilder` + `upcoming_labels`. Only reach for `cron-descriptor` if English
for arbitrary Custom expressions becomes a real need. Wake-edit has full surface
parity: engine `set_schedule_wake` + CLI `schedule wake` + UI row toggle + MCP
`schedule_set_wake` (config toggle, agent-safe; see [[destructive-op-mcp-parity]]).
