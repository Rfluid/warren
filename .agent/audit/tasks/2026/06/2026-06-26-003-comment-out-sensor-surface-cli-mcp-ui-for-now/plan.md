---
task_id: 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now
last_updated: 2026-06-26T21:55:00Z
---

# Plan

## Approach
Comment out only the **user-facing entry points** to sensors, leaving the core
types (`SensorKind`/`SensorBinding`/`SensorCursor`), the `warren-core::sensors`
module, and the `cursors` store table compiling and untouched. Literal `//`
comment-out so re-enable is a clean uncomment.

Three surfaces:
1. **CLI** (`warren-cli/src/main.rs`) — `Command::Sensor` variant + its dispatch
   arm, `enum SensorCmd` (and its orphaned `#[derive(Subcommand)]`), `fn sensor`,
   the `SensorKind` import, and the post-scaffold hint that named `warren sensor add`.
2. **MCP** (`warren-mcp/src/tools.rs`) — `sensor_list` tool definition + handler
   arm (default arm returns "unknown tool", so removal is safe).
3. **UI** (`warren-ui/src/app/state.rs`) — drop `Pane::Sensors` from `Pane::ALL`
   (size 11→10) so the tab disappears; keep the enum variant + render fns +
   match arms intact (`#[allow(dead_code)]` on the variant).

## Success criteria
- `cargo check --workspace` clean (0 errors, 0 warnings).
- No `warren sensor` CLI subcommand, no `sensor_list` MCP tool, no Sensors UI tab.
- Core sensor types/module/store + their tests unchanged.

## Risks
- Commenting `enum SensorCmd` orphans its `#[derive]` onto the next enum — caught
  and handled.
- Removing a `Pane::ALL` entry leaves the variant unconstructed → dead-code
  warning; silenced with `#[allow(dead_code)]` rather than deleting the variant.
