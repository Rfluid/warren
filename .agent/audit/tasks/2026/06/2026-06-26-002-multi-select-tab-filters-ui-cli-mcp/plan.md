---
task_id: 2026-06-26-002-multi-select-tab-filters-ui-cli-mcp
last_updated: 2026-06-26T20:57:22Z
---

# Plan

## Approach
Move tab filters (Tasks/Approvals/Feed) from "All + single" (`Option<T>`, None =
All) to multi-select with deselect (`Vec<T>`, empty = All). Empty set = "All"
pill; clicking a state pill toggles membership; clicking "All" clears.

1. warren-core `store.rs`: `list_tasks_page`/`count_tasks` take `&[TaskState]`
   (empty = no filter); build `state IN (?, …)` via `params_from_iter`.
   `engine.rs`: thread `&[TaskState]` through.
2. warren-cli `task list`: `--state` repeatable `Vec<String>`; parse each.
3. warren-mcp `task_list`: `state` accepts array of strings (single string still
   tolerated); parse all.
4. warren-ui `state.rs`: three filter fields `Option<T>` → `Vec<T>`; default
   approval filter `vec![Pending]`. `app.rs`: `status_filter_row` multi-select
   highlight + toggle; predicates use `is_empty() || contains`.

## Success criteria
- `cargo build` clean across workspace.
- Pills toggle independently; "All" clears; empty = show all.
- CLI `--state open --state done` and MCP `state:["open","done"]` union-filter.

## Risks
- Dynamic SQL IN-clause binding (mixed text + int params) — use `params_from_iter`.
- UI: `Vec` is not `Copy`; borrow filter instead of moving into iterator closures.
