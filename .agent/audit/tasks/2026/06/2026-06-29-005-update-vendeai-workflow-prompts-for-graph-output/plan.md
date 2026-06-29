---
task_id: 2026-06-29-005-update-vendeai-workflow-prompts-for-graph-output
last_updated: 2026-06-29T15:26:08Z
---

# Plan

## Approach
- Locate `vendeai` workflow prompt files from `state/workflows.json`.
- Preserve existing prompt changes and only add graph-output instructions.
- Update analysis-style Feed workflows to require Mermaid diagrams and demote
  markdown tables to compact supporting data.
- Verify by reviewing diffs and prompt searches.

## Success criteria
- Autocontratação analytics briefs require Mermaid funnel/comparison/root-cause
  visuals.
- Web push audit briefs require Mermaid status/verdict visuals.
- Prompt files still forbid outward messages and keep Feed as the deliverable.
- Existing unrelated workspace run/log artifacts are untouched.

## Risks
- Mermaid syntax must stay simple enough for Warren's renderer; prefer
  `flowchart` and `pie`.
