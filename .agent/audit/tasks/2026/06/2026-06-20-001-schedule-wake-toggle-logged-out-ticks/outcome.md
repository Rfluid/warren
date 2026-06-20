---
task_id: 2026-06-20-001-schedule-wake-toggle-logged-out-ticks
result: success
ended: 2026-06-20
---

# Outcome

## Result
Shipped both asks. Build/test/clippy green (30 tests incl. new wake test).

## What shipped
- `Schedule.wake` field + SQLite column/migration; threaded through core, CLI,
  MCP, UI.
- CLI: `schedule add --wake`, `schedule wake <id> on|off`, wake column in list.
- CLI: `timer install --linger` (logged-out ticks), `timer wake-sync` (RTC-wake
  system timer), wake-unit teardown on `timer uninstall`.
- Docs: `manuals/guides/scheduling.md` (new "Run while logged out" + "Keep the
  machine on" sections), `manuals/cli/schedule.md`.

## What was learned
- `WakeSystem=true` needs the **system** manager (root, `CAP_WAKE_ALARM`); user
  timers cannot program the RTC alarm → wake units must be system-level + sudo.
- RTC wake only resumes from **suspend**, never from full power-off (BIOS RTC /
  WoL only). Logged-out ticks = `loginctl enable-linger` (self-linger, no root).

## Follow-ups
- Hold the machine awake for the *duration* of a launched run (inhibitor lock in
  `warren tick` while the tmux session is alive), not just the ~150s wake hold.
- `EveryMinutes` wake maps to `OnCalendar=*:0/N` (best-effort across the hour) —
  fine for typical daily wakes; revisit if sub-hour wake schedules matter.
- No `manuals/cli/timer.md` yet (the whole `warren timer` command is undocumented
  beyond the scheduling guide).
