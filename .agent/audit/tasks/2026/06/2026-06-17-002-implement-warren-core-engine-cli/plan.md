---
task_id: 2026-06-17-002-implement-warren-core-engine-cli
last_updated: 2026-06-17T15:23:27Z
---

# Plan — implement warren core engine + CLI

## Goal
Turn the documented skeletons into a runnable, faithful v1 of warren-core +
warren-cli covering roadmap steps 1–4, honoring all five architecture invariants.

## Approach
- **warren-types**: add `Schedule`/`ScheduleSpec`, `SensorCursor`, timestamps,
  per-task auto-approve flag, draft fields on `ApprovalRequest`, default
  two-class policy, `is_outward()` classifier.
- **warren-core**:
  - `store` — per-workspace SQLite (`.warren/state.db`) + text export/import to
    `state/*.json` (git-synced-as-text, D1=b).
  - `registry` — machine-local global registry (`$WARREN_HOME/registry.json`) +
    workspace folder scaffolding (.agent, entrypoints, git init, first commit).
  - `approval` — enqueue applying policy; **outward .send can never be Auto**
    (invariant #2 clamp); approve/reject/execute.
  - `actuators` — dispatch git.commit / task.* / memory.write / *.send (outbox).
  - `scheduler` — schedule CRUD + `next_run` (EveryMinutes / DailyAt UTC) + tick.
  - `runner` — invoke Claude headless per workspace credential (pluggable/stub).
  - `docker` — wrap `docker compose` up/down/restart/ps.
  - `sync` — git commit (export text first) / push / pull (conflict surfacing).
  - `engine` — ties it together; in-process API boundary (Q5: in-process v1).
- **warren-cli**: clap-derive subcommands for every flow.
- **warren-ui**: stays a placeholder (GPUI needs a pinned Zed rev + GPU stack).

## Success criteria
- `cargo build` + `cargo clippy` clean; `cargo test` passes (policy invariant,
  store roundtrip, schedule next_run, text export/import).
- End-to-end CLI demo in a temp repo: add workspace → add task → propose outward
  send (lands as draft) → approve → fires to outbox → git commit.

## Risks
- GPUI not buildable offline without a pinned rev → UI stays placeholder (noted).
- Real Claude/Discord/WhatsApp I/O out of scope → runner & outward send are
  pluggable stubs that still pass through the gate (invariants preserved).
