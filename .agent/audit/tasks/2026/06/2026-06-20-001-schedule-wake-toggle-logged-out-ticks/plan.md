---
task_id: 2026-06-20-001-schedule-wake-toggle-logged-out-ticks
last_updated: 2026-06-20T02:00:21Z
---

# Plan

## Goal
1. **Wake toggle** — per-schedule `wake` flag. When set, wake the machine from
   suspend so the run fires on time. Mechanism: RTC-wake **system** timer
   (`WakeSystem=true`); user timers cannot program the RTC alarm.
2. **Logged-out ticks** — fire the user tick timer while logged out via
   `loginctl enable-linger`. Add `--linger` to `warren timer install`.

## Approach
- `warren-types`: add `wake: bool` (serde default) to `Schedule`.
- `warren-core/store`: schema column + `ALTER TABLE` migration; thread `wake`
  through `upsert_schedule`, `import_text`, `row_to_schedule`.
- `warren-core/scheduler::new_schedule` + `engine::add_schedule`: take `wake`.
- `warren-cli`: `--wake` on `schedule add`; show wake in `schedule list`.
- `warren-mcp` + `warren-ui`: thread `wake` through their add paths.
- `warren-cli timer`:
  - `install --linger` → `loginctl enable-linger $USER`.
  - new `wake-sync`: gather enabled+wake schedules across all workspaces,
    generate one `warren-wake.{service,timer}` system unit pair (multiple
    `OnCalendar=`, `WakeSystem=true`), install via sudo. Service holds the box
    awake (~2.5 min via `systemd-inhibit`) so the user tick (≤60s) catches the
    now-due schedule and launches it.
  - `install` auto-runs wake-sync when wake schedules exist; `uninstall`
    removes the wake units too.

## Success criteria
- `cargo build` + `cargo test` green.
- `schedule add --wake` persists `wake=true`; survives reopen (migration).
- `warren timer wake-sync` writes valid units (one OnCalendar per wake schedule).

## Risks
- WakeSystem wakes only from **suspend**, NOT full power-off (needs BIOS RTC /
  WoL). Must be documented honestly.
- Wake units are system-level → require sudo; departs from pure user-level model.
