---
task_id: 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now
---

# Steps

1. Mapped the sensor footprint (`git grep -i sensor`): ~87 references across
   `warren-types`, `warren-core`, `warren-cli`, `warren-ui`, `warren-mcp`, plus
   manuals/docs. Confirmed the core split: types in `warren-types`, `sensors`
   module + `cursors` store table in `warren-core`, surface in cli/ui/mcp.
2. Clarified scope with the user: **surface-only**, **literal `//` comment-out**
   (not a feature gate), + open this audit task as the follow-up. Did NOT touch
   `warren-types` types, `warren-core/src/sensors.rs`, or the store cursor
   methods/table — they keep compiling and their tests keep passing.
3. CLI: commented the `Command::Sensor` variant, its dispatch arm, `enum SensorCmd`,
   `fn sensor`, and the `SensorKind` import.
   - Dead end: commenting `enum SensorCmd` left `#[derive(Subcommand)]` attached to
     the following `enum McpCmd` → E0119 conflicting impls. Fixed by commenting the
     orphaned derive too.
   - Updated the post-`workspace add` hint from "Bind a sensor with `warren sensor
     add`" to "Wrap an upstream MCP server with `warren mcp add`".
4. MCP: commented the `sensor_list` tool def + its handler arm. Safe because the
   dispatch has a default `other => Err("unknown tool '{other}'")` arm.
5. UI: removed `Pane::Sensors` from `Pane::ALL` (`[Pane; 11]` → `[Pane; 10]`) to
   hide the tab. Kept the variant, `render_sensors`/`render_sensor_form`, and all
   match arms intact; added `#[allow(dead_code)]` + a note on the variant to
   silence the now-unconstructed-variant warning.
6. `cargo check --workspace` → 0 errors, 0 warnings.
