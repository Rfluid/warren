---
task_id: 2026-06-29-001-ui-edit-schedule-wake-cron-builder
last_updated: 2026-06-29T13:54:22Z
---

# Plan

## Approach

### Part A — wake editable on existing schedules
- `state.rs`: add `set_schedule_wake(id, wake)` mirroring `set_schedule_agent`,
  status message reminds to run `warren timer wake-sync` (sudo).
- `app.rs` rows: wake indicator chip + "Wake: on/off" toggle button.

### Part B — cron builder (no cron literacy required)
- `state.rs`: `CronMode` (Minutes/Hourly/Daily/Weekly/Monthly/Custom) +
  `CronBuilder { mode, interval, minute, hour, weekdays, dom }` with
  `to_cron()` → 5-field expr and `describe()` → plain English. Custom falls
  back to the raw text field.
- `core/scheduler.rs`: `upcoming` + `upcoming_labels` (chrono UTC) so the form
  previews the next real fire times. Date formatting stays in core.
- `app.rs`: `render_cron_builder` — mode pills, per-mode steppers / weekday
  toggles, raw field for Custom, live description, next-3-runs preview.

## Success criteria
- Schedule rows show + toggle wake; persists across reload.
- Non-expert picks "Daily at 09:30" without typing cron; preview shows next
  real fire times; Add stores the right expression.
- `cargo build -p warren-ui`, `cargo test -p warren-core`, clippy clean.

## Risks
- No new external dep (young 0.1.x cron-helper crates avoided); builder +
  next-runs preview from the existing `cron` crate is the reliable path.
- MCP wake-edit parity was a follow-up on this task: expose the safe
  `schedule_set_wake` config toggle without adding any approval bypass.
