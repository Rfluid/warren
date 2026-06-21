---
task_id: 2026-06-21-001-schedules-run-workflows
last_updated: 2026-06-21T23:06:19Z
---

# Plan — schedules run workflows

## Goal
Make schedules schedule a **workflow** (named, reusable agent prompt runnable
any time) instead of carrying an inline prompt. Full CRUD + run for workflows on
MCP, CLI, and UI.

## Decisions (confirmed with user)
- Schedule references a workflow by **stable id** (`workflow_id`).
- `command` + `args` move onto **Workflow**. Schedule keeps `spec, name,
  enabled, wake, last_run`.
- Migration **auto-extracts** one workflow per existing schedule (named after
  the schedule), then links it.
- Run-anytime surfaces: MCP, CLI, UI — all with add/change/delete/list.
- Schedule keeps its own `name` (label + tmux session name).

## Approach
1. types: add `Workflow`; change `Schedule` (drop command/args, add workflow_id).
2. core/store: `workflows` table + CRUD; migrate legacy `schedules` table
   (rebuild, extract workflows); text-sync `workflows.json`; `import_text`
   handles legacy + new `schedules.json`.
3. core/error: `WorkflowNotFound`.
4. core/engine + workflow module: workflow CRUD + `run_workflow`; schedule
   add/run/tick resolve workflow.
5. MCP tools: `workflow_*` + reshape `schedule_add`.
6. CLI: `workflow` subcommand + reshape `schedule add`.
7. UI: workflows section + schedule form workflow picker.
8. Tests, docs frontmatter refresh, memory entry.

## Success criteria
- `cargo test` green; `cargo build` across workspace.
- Existing schedule (legacy text/db) migrates: a workflow appears, schedule
  points at it, still fires.
- A workflow can be created/edited/deleted/run from each of MCP, CLI, UI.

## Risks
- SQLite table rebuild migration must be idempotent + preserve last_run.
- Legacy git-text (`schedules.json` with command/args) must convert losslessly.
