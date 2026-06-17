---
task_id: 2026-06-17-002-implement-warren-core-engine-cli
result: success
ended: 2026-06-17
---

# Outcome

## Result
success — roadmap Steps 1–4 implemented and verified end-to-end; workspace
builds and `cargo clippy --workspace --all-targets` is clean; 10 tests pass.

## What shipped
- **warren-types**: `Schedule`/`ScheduleSpec` (with `next_run`/`is_due`),
  `SensorCursor`, timestamps + per-task `auto` toggle, draft/reason/source on
  `ApprovalRequest`, `ApprovalState::Forbidden`, `is_outward()`,
  `ApprovalPolicy::default()` (two-class).
- **warren-core**: real modules — `store` (SQLite + git-synced-as-text export/
  import), `registry` (machine-local + workspace scaffolding + first commit),
  `approval` (gate, outward-can-never-be-Auto), `actuators` (git.commit /
  task.* / memory.write / outward `*.send` → git-tracked outbox + audit log),
  `scheduler`, `runner` (`claude -p` headless, isolated `CLAUDE_CONFIG_DIR`),
  `docker`, `sync` (commit/push/pull --rebase + conflict surfacing), `sensors`
  (pull-only trait + cursor poll), and the `Engine` API façade.
- **warren-cli**: full clap surface for every flow (workspace/sensor/task/queue/
  schedule/sync/docker/tick/run).
- **warren-ui**: text dashboard over the same `Engine` API (GPUI stand-in).
- Docs/roadmap refreshed to match; `Cargo.toml` skeleton comments corrected.

## What was learned
- `libsqlite3-sys ≥ 0.38` uses the unstable `cfg_select!` macro and won't build
  on stable rustc → see `.agent/memory/lessons/`. Pin `rusqlite 0.37` +
  `libsqlite3-sys =0.35.0`.

## Follow-ups
- Step 0/Q1: real multi-subscription Claude auth spike (credential-dir wiring is
  in place; auth mechanics unverified against a live subscription).
- Real Discord sensor adapter (Step 3) and WhatsApp bridge compose + adapter
  (Step 6); pin a GPUI Zed rev to wire the actual desktop UI (Step 5).
- Wire D2 auto-sync cadence (debounced commit/push, poll-pull) into a daemon;
  v1 exposes the manual + tick primitives the daemon will drive.
