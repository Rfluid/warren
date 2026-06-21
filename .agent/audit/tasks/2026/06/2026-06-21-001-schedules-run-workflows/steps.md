---
task_id: 2026-06-21-001-schedules-run-workflows
---

# Steps

1. Explored schedule feature: `Schedule` carried inline `command`/`args`; no
   `Workflow` entity existed (`.agent/workflows/` empty). Confirmed "workflows"
   meant a new first-class entity.
2. Asked user 4 design questions → ref by **id**; command/args on **workflow**;
   **auto-extract** legacy schedules; surfaces = MCP + CLI + UI, full CRUD.
3. types: added `Workflow`, reshaped `Schedule`.
4. store: `workflows` table + CRUD; `migrate_legacy_schedules` (rebuild table,
   detect via pragma `command` column); text-sync `workflows.json`; `import_text`
   reads schedules as raw JSON to convert legacy entries. Added 2 tests.
5. error/scheduler/engine: new errors, `new_workflow`, workflow CRUD +
   `run_workflow`, schedule add/run/tick resolve workflow.
6. MCP tools, CLI `workflow` subcommand + reshaped `schedule add`.
7. UI: Workflows pane (add/edit/delete/run) + schedule-form workflow picker.
8. Docs + pre-pr gate (all pass) + outcome/memory.
