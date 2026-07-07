---
task_id: 2026-07-07-001-brief-create-ui-and-edit-engine-cli-mcp-ui
result: success
ended: 2026-07-07T13:45:00Z
---

# Outcome

## Result
Success. Full CRUD parity for briefs across Engine/CLI/MCP/UI: create was
already CLI-only, now also in UI; edit added end-to-end (was missing on every
surface).

## What shipped
- `Engine::edit_brief` (crates/warren-core/src/engine/tasks.rs) — partial
  update, reuses `upsert_brief`/`Error::BriefNotFound`.
- `warren feed edit` CLI subcommand (cli.rs + commands/feed.rs).
- `feed_edit` MCP tool (crates/warren-mcp/src/tools/workspace.rs).
- UI Feed pane: "+ New brief" create form and inline pencil-edit form
  (state.rs, state/core.rs, state/tasks.rs, app.rs, app/feed.rs).
- Docs: manuals/cli/feed.md, manuals/mcp.md, docs/engineering/feed.md updated
  (last_verified bumped, new command/tool documented).
- Memory: `.agent/memory/lessons/clap-optional-vec-cannot-express-clear.md`.

## What was learned
`clap`'s `Option<Vec<T>>` can't express "flag given, explicitly empty" (needs
≥1 value per occurrence) — a permanent CLI/MCP asymmetry for "clear a
collection field", not a bug. See the new lesson memory.

## Follow-ups
- UI change is compile/clippy-verified only — not runtime-tested (headless
  env, GPUI desktop app). User should launch `warren-ui` and click through
  create/edit once before relying on it.
