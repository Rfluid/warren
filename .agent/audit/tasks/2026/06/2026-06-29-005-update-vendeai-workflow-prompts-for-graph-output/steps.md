---
task_id: 2026-06-29-005-update-vendeai-workflow-prompts-for-graph-output
---

# Steps

<chronological log of decisions, dead ends, key actions>
- Located `vendeai` workspace at
  `/home/rfluid/development/warren-workspaces/vendeai`.
- Read workspace `AGENTS.md`, `.agent/context/repos.md`, `state/workflows.json`,
  and prompt files.
- Found `autocontratacao-analytics` workflow prompt already had local edits
  around Sentry/DB interpretation; preserved those.
- Added an autocontratação Visual output contract requiring Mermaid:
  funnel graph, AI-vs-autocontratação comparison graph, and root-cause map.
- Found `web-push-audit` is also an analysis-style Feed workflow; updated it to
  require Mermaid status mix and verdict-map diagrams.
- Verified final prompt files contain the expected Mermaid sections via `rg`.
- Noted existing untracked workspace artifacts `.agent/audit/runs/...` and
  `logs/`; left untouched.
