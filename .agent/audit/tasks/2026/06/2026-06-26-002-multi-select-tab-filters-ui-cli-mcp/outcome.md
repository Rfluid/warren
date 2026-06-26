---
task_id: 2026-06-26-002-multi-select-tab-filters-ui-cli-mcp
result: success
ended: 2026-06-26
---

# Outcome

## Result
Tab filters (Tasks/Approvals/Feed) are now multi-select with deselect. Empty
selection = "All". Propagated through UI, CLI, MCP, and the core query layer.

## What shipped
- core: `list_tasks_page`/`count_tasks` take `&[TaskState]` (empty = all); dynamic
  `state IN (…)` via `params_from_iter`.
- cli: `task list --state` repeatable (union); omit for all.
- mcp: `task_list` `state` accepts an array of state strings (bare string still ok).
- ui: filter fields `Option<T>` → `Vec<T>`; `toggle_filter` + multi-select pills;
  "All" pill clears. Default approval filter stays Pending.
- docs: manuals/cli/task.md, manuals/mcp.md.

## What was learned
- Model "All" as empty collection rather than a sentinel — `status_filter_row`'s
  None-entry maps cleanly to "clear".
- rusqlite dynamic IN-clause: `params_from_iter` over `Vec<SqlValue>` mixing text +
  ints; query_map result must be bound to a local before the block ends (E0597).

## Follow-ups
- None. Approval/feed filters are client-side only; no DB change needed there.
