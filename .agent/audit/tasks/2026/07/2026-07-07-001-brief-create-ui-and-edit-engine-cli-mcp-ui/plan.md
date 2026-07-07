---
task_id: 2026-07-07-001-brief-create-ui-and-edit-engine-cli-mcp-ui
last_updated: 2026-07-07T13:09:51Z
---

# Plan

## Approach
Full plan at /home/rfluid/.claude/plans/zazzy-meandering-sparrow.md. Summary:
1. Engine: `edit_brief` in `engine/tasks.rs` (partial update, reuses `upsert_brief`/`BriefNotFound`).
2. CLI: `FeedCmd::Edit` + handler, mirrors `QueueCmd::Edit`.
3. MCP: `feed_edit` tool def + dispatch, mirrors `queue_edit`.
4. UI: brief create form (mirrors `tasks.rs`) + brief edit-in-place form (mirrors `workflows.rs`), new `AppState` fields/methods, new `TextInput` entities.

## Success criteria
- `cargo build --workspace` + `cargo clippy --workspace` clean.
- CLI: post → edit (partial) → show confirms only touched fields changed.
- MCP: `feed_edit` round-trips correctly, tags omit vs empty-array semantics correct.
- UI compiles; manual verification left to user (headless env, GPUI desktop app).

## Risks
- UI closure branches (edit-row-swap) must unify to `AnyElement` type — small refactor of existing `render_feed` map arm.
- Tags optionality (`Option<Vec<String>>`) must survive clap parsing correctly (absent vs empty).
