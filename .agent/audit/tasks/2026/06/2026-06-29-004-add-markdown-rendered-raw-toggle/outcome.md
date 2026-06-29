---
task_id: 2026-06-29-004-add-markdown-rendered-raw-toggle
result: complete
ended: 2026-06-29T15:24:58Z
---

# Outcome

## Result
Complete.

## What shipped
- Every current Warren UI markdown preview surface now has a compact
  Preview/Raw segmented toggle at the top-right of the markdown block.
- Toggle state is pure UI state keyed by object id, so it survives refreshes
  while the task/brief/workflow remains visible.
- Raw mode shows original markdown source in a selectable, horizontally
  scrollable source block.
- Rendered mode keeps the existing block-granular collapse/expand behavior.

## What was learned
- Warren currently renders markdown in three places: task details, Feed brief
  bodies, and workflow prompts.

## Follow-ups
- Visual QA in a desktop GPUI session for final spacing/positioning polish.
