---
task_id: 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now
result: success
ended: 2026-06-26T21:55:00Z
---

# Outcome

## Result
Sensor user-facing surface commented out across CLI, MCP, and UI. Core sensor
types/module/store left intact and compiling. `cargo check --workspace` clean.

## What shipped
- `warren-cli/src/main.rs` — commented `Command::Sensor` + dispatch arm,
  `enum SensorCmd` + its derive, `fn sensor`, `SensorKind` import; retargeted the
  scaffold hint to `warren mcp add`.
- `warren-mcp/src/tools.rs` — commented the `sensor_list` tool def + handler arm.
- `warren-ui/src/app/state.rs` — dropped `Pane::Sensors` from `Pane::ALL`
  (11→10); kept variant + render fns + match arms, `#[allow(dead_code)]` on the
  variant.

## What was learned
- Commenting a clap subcommand enum orphans its `#[derive(Subcommand)]` onto the
  next enum — comment the derive in the same edit.
- Dropping a `Pane::ALL` entry is the minimal way to hide a GPUI tab without
  touching the variant or its match arms (avoids non-exhaustive-match churn).

## Follow-ups
- **Re-enable or remove the sensor surface** when roadmap Step 7 lands. Re-enable
  = uncomment the blocks marked with this task id (grep
  `2026-06-26-003-comment-out-sensor-surface`). Removal = delete them plus the
  core `SensorKind`/`SensorBinding`/`SensorCursor` types, `warren-core::sensors`,
  and the `cursors` store table/methods (the broader Step 7 work).
- **Docs not yet updated** (deferred to that follow-up): `manuals/cli/sensor.md`,
  `manuals/mcp.md` (`sensor_list` row), `manuals/ui/desktop.md` (Sensors pane),
  `manuals/cli/workspace.md`, `manuals/cli/task.md` `--source` example. They still
  describe the now-disabled surface; the code blocks are the source of truth.
