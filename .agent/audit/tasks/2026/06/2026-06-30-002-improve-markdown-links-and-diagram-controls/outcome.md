---
task_id: 2026-06-30-002-improve-markdown-links-and-diagram-controls
result: completed
ended: 2026-06-30T19:08:00Z
---

# Outcome

## Result
Fixed the main behaviors available in Warren's current UI layer.

## What shipped
- Links preserve URL ranges, use the link cursor, open on left click, and copy
  their URL on right click.
- Per-diagram Preview/Code segmented toggles for rendered graph blocks.
- Mermaid theme colors now track Warren panel/surface/border/text colors more
  like Zed's active-theme mapping.
- Markdown render call sites now use `markdown::has_more` for chevrons and
  render once through `markdown_view` with diagram controls.

## What was learned
- Zed's visible `Copy Link` menu depends on its `ContextMenu`/`right_click_menu`
  UI components, which Warren does not currently have. Warren now supports the
  core behavior directly on right click; a reusable context-menu layer would be
  needed to match the visible popup exactly.

## Follow-ups
- Build a small Warren context-menu primitive if we want a visible `Copy Link`
  popup matching Zed instead of direct right-click copy.
