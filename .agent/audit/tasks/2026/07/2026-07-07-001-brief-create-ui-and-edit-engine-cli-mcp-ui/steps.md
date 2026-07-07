---
task_id: 2026-07-07-001-brief-create-ui-and-edit-engine-cli-mcp-ui
---

# Steps

<chronological log of decisions, dead ends, key actions>

- Explored: Brief already existed as Feed's payload type with CRUD except UI
  create and edit (any surface). Store `upsert_brief` already an upsert, so
  edit needs no new store method.
- Explored UI patterns: Tasks' create-form toggle (tasks.rs) and Workflows'
  inline pencil-edit row-swap (workflows.rs) were the closest templates;
  Approval's `edit_approval`/`approval::edit` was the template for partial
  update semantics (minus the pending-state guard, which briefs don't have).
- Implemented `Engine::edit_brief` (engine/tasks.rs), `FeedCmd::Edit` (CLI),
  `feed_edit` MCP tool, and UI create/edit forms for the Feed pane (state
  fields, TextInput entities, state methods, render changes in feed.rs).
- `cargo build --workspace` and `cargo clippy --workspace --all-targets`: clean.
- Verified CLI end-to-end against a scratch workspace: `feed post` → `feed
  edit --title` only changed the title, left body/tags/source untouched.
- Verified MCP end-to-end by driving the `warren-mcp` binary directly over
  stdio (`WARREN_WORKSPACE=briefws`): `feed_post` → `feed_edit` (partial
  title) confirmed untouched fields, then `feed_edit` with `tags: []`
  confirmed explicit clear works.
- Dead end: tried to clear tags via CLI (`--tag` with no value) — clap
  rejects it (needs ≥1 value per occurrence). Documented as a permanent
  CLI/MCP asymmetry rather than reworking the flag grammar (would break
  consistency with `feed post`'s repeatable `--tag` style). Recorded as a
  memory lesson.
- UI change not runtime-verified (headless environment, GPUI desktop app) —
  compile + clippy clean only; said so explicitly rather than claiming it
  works.
- Updated manuals/cli/feed.md, manuals/mcp.md, docs/engineering/feed.md
  (last_verified bump + new `feed edit`/`feed_edit` sections) and added a
  memory lesson on the clap Option<Vec<T>> clear-semantics gap.
