---
task_id: 2026-06-18-002-add-ui-delete-task-across-surfaces
result: success
ended: 2026-06-18
---

# Outcome

## Result
Task deletion shipped on all four surfaces, UI included.

## What shipped
- `Store::delete_task`, `Engine::delete_task` (TaskNotFound on miss).
- CLI `warren task remove <ws> <id>`.
- MCP `task_delete` tool.
- UI red **Delete** button on each task card.
- Manuals updated: cli/task.md, mcp.md, ui/desktop.md.

## What was learned
- Destructive-op parity rule of thumb: an internal destructive op (no outward
  wire act) is allowed on MCP — precedent is `schedule_remove`. Only outward
  acts are barred from the agent (invariant 2).

## Follow-ups
- None. UI delete has no confirm dialog — acceptable (CLI/MCP have none either),
  revisit if accidental deletes become a problem.
