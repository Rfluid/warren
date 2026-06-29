---
task_id: 2026-06-29-001-ui-edit-schedule-wake-cron-builder
result: shipped
ended: 2026-06-29T14:35:00Z
---

# Outcome

## Result
shipped

## What shipped
- Wake is now editable on existing schedules: each row shows a `wake` chip when
  on and a `Wake: on/off` toggle that calls the new `AppState::set_schedule_wake`
  (wrapping the existing `Engine::set_schedule_wake`). Status line reminds the
  user to run `warren timer wake-sync` (sudo).
- Cron builder in the add-schedule form: frequency pills (Every N min / Hourly /
  Daily / Weekly / Monthly / Custom), `−`/`+` steppers, weekday toggles, a
  plain-English summary, and a next-3-runs preview. Non-experts never type cron;
  Custom keeps the raw field.
- core: `scheduler::upcoming` + `upcoming_labels` (chrono UTC), +2 tests.
- Docs: `manuals/guides/scheduling.md` UI section + frontmatter refresh.
- All green: build (default + no-default-features), clippy, 57 workspace tests.

## What was learned
- Avoided young 0.1.x cron-helper crates; deriving English from the builder
  model + previewing real fire times via the existing `cron` crate is more
  reliable and adds no dependency.

## Follow-ups
- DONE: closed the MCP parity gap — added `schedule_set_wake` tool
  (tools.rs def + dispatch, manuals/mcp.md row). Now engine + CLI + UI + MCP all
  cover wake-edit. Safe agent op (config toggle, not an approval bypass).
- Optional: `cron-descriptor` for English on arbitrary Custom expressions if
  next-runs preview proves insufficient.
