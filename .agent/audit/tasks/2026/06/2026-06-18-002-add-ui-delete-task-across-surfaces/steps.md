---
task_id: 2026-06-18-002-add-ui-delete-task-across-surfaces
---

# Steps

- Traced existing task ops across surfaces; found no delete anywhere.
- Used `delete_schedule` as the template (store bool + engine NotFound wrap).
- Decided MCP gets `task_delete`: `schedule_remove` precedent + deletion is
  internal, so invariant 2 (human gate on outward acts) doesn't apply.
- Wired: store.rs → engine.rs → CLI `TaskCmd::Remove` → MCP `task_delete` →
  UI `AppState::delete_task` + red Delete button (`theme::DANGER`).
- Hit a transient build error (`agent_box_open` missing in initializer) from a
  concurrent edit to state.rs; resolved by the time I rebuilt — not mine.
- `cargo build` (4 crates) clean; `cargo test -p warren-core` 7 passed;
  `cargo clippy` (core/cli/mcp) clean.
- Updated manuals: cli/task.md, mcp.md, ui/desktop.md (+ frontmatter dates).
