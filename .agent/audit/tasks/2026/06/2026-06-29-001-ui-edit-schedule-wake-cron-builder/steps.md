---
task_id: 2026-06-29-001-ui-edit-schedule-wake-cron-builder
---

# Steps

- Mapped the surface: `wake` is a per-schedule RTC-wake flag (warren-types
  `Schedule.wake`); engine `set_schedule_wake` + CLI `schedule wake` already
  existed. UI exposed wake only in the add-form (`render_wake_toggle`), never on
  existing rows → root cause of "can't edit wake".
- Cron was a single raw text field — expert-only.
- Decided: no new external dep. Surveyed `english-to-cron`, `cron-descriptor`,
  `cronspeak` — all 0.1.x. Builder-derived English + next-runs preview from the
  existing `cron` crate (source of truth) is more reliable.
- core/scheduler.rs: added `upcoming` + `upcoming_labels` (chrono UTC labels) so
  the UI previews real fire times without its own date lib. +2 tests.
- state.rs: `CronMode`, `CronField`, `CronBuilder` (to_cron/describe/adjust/
  bounds), `cron_builder` field, `set_schedule_wake` action.
- app.rs: `render_cron_builder` (mode pills, steppers, weekday picker, live
  description, next-3-runs preview), `effective_cron`, `cron_preview`; wake chip
  + `Wake: on/off` toggle on each schedule row; Add path uses effective_cron and
  resets the builder.
- Verified: `cargo build -p warren-ui` (default + `--no-default-features`),
  `cargo clippy -p warren-ui -p warren-core` clean, `cargo test --workspace` 57
  pass, `cargo fmt`.
- Updated `manuals/guides/scheduling.md` (UI builder + row wake toggle), bumped
  frontmatter, added warren-ui to source_refs.
