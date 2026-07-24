---
id: systemd-rtc-wake-needs-root
type: fact
title: RTC wake needs a root system timer; logged-out ticks need linger
status: current
version: 0.1.0
last_updated: 2026-06-20
last_verified: 2026-06-20
discovered: 2026-06-20
source_task: 2026-06-20-001-schedule-wake-toggle-logged-out-ticks
source_refs:
  - path: crates/warren-cli/src/main.rs
owner: "@rfluid"
confidence: high
tags: [scheduling, systemd, wake, linger]
---

# RTC wake needs a root system timer; logged-out ticks need linger

## What
A systemd `[Timer]` with `WakeSystem=true` (which programs the hardware RTC
alarm to wake the box) only works in the **system** manager — it needs root /
`CAP_WAKE_ALARM`. A `systemctl --user` timer **cannot** wake the machine. So
warren's wake feature installs `warren-wake.{service,timer}` into
`/etc/systemd/system` via `sudo` (the one non-user-level part), separate from the
user-level `warren-tick.timer`. RTC wake only resumes from **suspend/sleep**,
never from a full power-off (that needs a BIOS RTC alarm or Wake-on-LAN).
Firing the user tick timer while logged out is unrelated: it needs
`loginctl enable-linger <user>` (self-linger, no root) — surfaced as
`warren timer install --linger`.

## Why it matters
Saves the dead end of trying to make a `--user` timer wake the system, and the
false promise that any software can wake a powered-off machine. The wake timer
deliberately doesn't run `warren tick` itself (would run as root with the wrong
HOME); it just holds the box awake ~150s via `systemd-inhibit` so the user tick
catches the now-due schedule.

## How to apply
Touching warren scheduling/wake/timer code: keep wake units system-level + sudo,
keep tick units user-level, and document "suspend only" honestly. For any
"run while logged out" requirement, reach for linger, not a system service.
Related: [[ui-hands-off-to-user-terminal]].
