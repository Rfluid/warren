---
task_id: 2026-06-20-001-schedule-wake-toggle-logged-out-ticks
---

# Steps

- Mapped scheduling: user-level `warren-tick.timer` → `warren tick` →
  `spawn_detached` tmux. No wake/suspend handling existed.
- Decision (user): wake via **RTC system timer** (`WakeSystem=true`), implement
  both wake toggle + logged-out support.
- Key constraint confirmed: `WakeSystem=` needs the system manager (root) +
  `CAP_WAKE_ALARM`; user timers can't program the RTC. So wake units must live
  in `/etc/systemd/system` and install via `sudo`. Departs from warren's
  otherwise pure user-level model — accepted.
- Added `wake: bool` to `Schedule` (serde default) → threaded through
  store schema + `ALTER TABLE` migration, `upsert_schedule`, text import,
  `row_to_schedule`, `scheduler::new_schedule`, `engine::add_schedule`,
  plus new `engine::set_schedule_wake`.
- CLI: `schedule add --wake`, `schedule wake <id> on|off`, `wake` column in
  list. `timer install --linger` (runs `loginctl enable-linger`),
  `timer wake-sync`, wake-unit teardown on `uninstall`. `timer()` now takes
  `&Engine` to enumerate wake schedules across workspaces.
- MCP `schedule_add` + UI add-schedule form gained a `wake` toggle.
- Architecture of wake unit: ONE `warren-wake.timer` with one `OnCalendar=` per
  wake schedule + `WakeSystem=true`; the paired oneshot service just holds the
  box awake ~150s (`systemd-inhibit --what=sleep sleep 150`) so the user tick
  (≤60s) catches the now-due schedule. The wake service does NOT run `warren
  tick` (would run as root, wrong HOME).
- `remove_wake_units` guards on file existence so the empty path never prompts
  sudo (`/etc/systemd/system` is world-readable).
- Verified: `cargo build`/`test`/`clippy` green; added engine test
  `schedule_wake_flag_persists_and_toggles` (covers migration round-trip);
  `systemd-analyze verify` clean on a generated wake timer; CLI e2e smoke
  (add --wake → list → toggle off → wake-sync empty path, no sudo prompt).
