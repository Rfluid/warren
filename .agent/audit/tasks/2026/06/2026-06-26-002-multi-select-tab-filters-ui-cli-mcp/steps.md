---
task_id: 2026-06-26-002-multi-select-tab-filters-ui-cli-mcp
---

# Steps

- Mapped filters: 3 panes (Tasks/Approvals/Feed), all `Option<T>` (None = All)
  single-select via shared `status_filter_row`. Core query layer `list_tasks_page`
  / `count_tasks` took `Option<TaskState>`; CLI `--state` single; MCP `state` string.
- Decision: empty collection = "All" (keeps the "All" pill); state field becomes
  `Vec<T>`. Used `Vec` not `HashSet` — tiny enum sets, avoids Hash derives, and
  membership check is cheap.
- core/store.rs: `list_tasks_page`/`count_tasks` now `&[TaskState]` (empty = all);
  dynamic `state IN (?, …)` via `params_from_iter` + `SqlValue` binds. Lifetime: had
  to bind `let v = stmt.query_map(...)?; v` inside each branch (temporary-drop E0597).
- cli: `--state` → repeatable `Vec<String>`, parse each.
- mcp: `state` schema → array of enum strings; added `parse_states` accepting array
  OR bare string (back-compat); empty = all.
- ui: 3 fields → `Vec<T>`; default approval = `vec![Pending]`. Added `toggle_filter`
  free fn; `status_filter_row` highlights "All" when empty, each pill when in set;
  predicates `is_empty() || contains`. `Vec` not `Copy` → borrow filter before iter.
- Verified: `cargo build --workspace` clean, `cargo test -p warren-core` 43 pass,
  clippy clean (fixed `repeat().take()` → `vec!["?"; n]`).
- Docs: refreshed manuals/cli/task.md + manuals/mcp.md (repeatable/array state).
