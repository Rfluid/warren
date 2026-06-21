---
task_id: 2026-06-21-001-schedules-run-workflows
result: success
ended: 2026-06-21
---

# Outcome

## Result
Success. Schedules now run **workflows** instead of carrying an inline prompt.
All pre-PR gates pass (fmt, clippy, 35 tests, selectable-text, audit, release).

## What shipped
- New `Workflow` type (`warren-types`): `{id, workspace, name, command, args,
  created_at, updated_at}`. `Schedule` drops `command`/`args`, gains `workflow_id`.
- Store: `workflows` table + CRUD + `workflow_in_use`; legacy `schedules` table
  rebuilt on open (`migrate_legacy_schedules`) extracting one workflow per
  schedule; text-sync `workflows.json`; `import_text` reads schedules as raw
  JSON so legacy entries (inline command/args) convert too. 2 migration tests.
- Engine: workflow CRUD + `run_workflow`; `add_schedule` takes `workflow_id`
  (rejects missing); `run_schedule`/`tick` resolve the workflow (tick skips a
  schedule whose workflow was deleted). `Error::WorkflowNotFound`/`WorkflowInUse`.
- MCP: `workflow_add/list/update/remove/run`; `schedule_add` now `workflow_id`.
- CLI: `warren workflow add|list|update|remove|run`; `schedule add` `<workflow_id>`.
- UI: new **Workflows** pane (create/edit/delete/run); schedule form picks a
  workflow via pills; schedule row shows workflow name.
- Docs: data-model.md, cli/schedule.md, new cli/workflow.md, guides/scheduling.md,
  ui/desktop.md, manuals/README.md.

## What was learned
- Durable state is git-text; the DB is rebuildable. Real migration burden is at
  the **text layer** — `import_text` must read legacy `schedules.json` (with
  `command`/`args`, no `workflow_id`) and synthesize workflows, not just the DB.
- SQLite can't drop a NOT NULL column in place → rebuild the table
  (`schedules_v2` → copy → drop → rename), guarded by a `pragma_table_info`
  check on the legacy `command` column for idempotency.

## Follow-ups
- Consider letting a schedule override workflow args per-run (deferred; args live
  on the workflow for now).
