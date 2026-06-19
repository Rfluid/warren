---
task_id: 2026-06-18-002-add-ui-delete-task-across-surfaces
last_updated: 2026-06-18T17:55:58Z
---

# Plan

UI-driven request to delete a task, but honoring surface-parity
(`.agent/context/conventions.md`): Engine first, then CLI / UI / MCP.

## Approach
- `store.delete_task(id) -> Result<bool>` (mirror `delete_schedule`).
- `engine.delete_task(ws, id) -> Result<()>`, `TaskNotFound` on unknown id.
- CLI: `TaskCmd::Remove { workspace, id }`.
- MCP: `task_delete` tool.
- UI: red **Delete** button per task card → `AppState::delete_task`.
- Docs: CLI task, MCP, desktop manuals + frontmatter refresh.

## Success criteria
- All four surfaces reach the op; workspace builds; core tests + clippy clean.

## Risks
- MCP exposing a destructive op to the agent. Mitigated: parity holds —
  `schedule_remove` (also destructive, internal) is already agent-exposed;
  deletion is internal work, not an outward act, so invariant 2 is untouched.
