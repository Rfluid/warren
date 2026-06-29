---
task_id: 2026-06-29-005-update-vendeai-workflow-prompts-for-graph-output
result: complete
ended: 2026-06-29T15:28:56Z
---

# Outcome

## Result
Complete.

## What shipped
- Updated `vendeai/.agent/prompts/autocontratacao-analytics.md` with a Visual
  output contract requiring Mermaid:
  - autocontratação funnel graph
  - AI vs autocontratação comparison graph
  - root-cause map
- Updated `vendeai/.agent/prompts/web-push-audit.md` with Mermaid status mix
  and verdict-map requirements.
- Both prompts now explicitly prefer graphs over dense markdown tables, while
  allowing compact tables only for exact supporting values.

## What was learned
- The `vendeai` workspace has two analysis-style Feed workflows:
  `autocontratacao-analytics` and `web-push-audit`.

## Follow-ups
- Run the workflows and visually inspect the resulting Feed briefs in Warren UI.
