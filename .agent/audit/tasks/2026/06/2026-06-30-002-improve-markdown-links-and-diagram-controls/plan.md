---
task_id: 2026-06-30-002-improve-markdown-links-and-diagram-controls
last_updated: 2026-06-30T18:56:11Z
---

# Plan

## Approach
- Fetch Zed and inspect markdown preview link handling, Mermaid theme, and
  Mermaid preview/code controls.
- Preserve link destination ranges in Warren markdown parsing.
- Teach Warren selectable text to open links on left click and copy URLs on
  right click while keeping drag-to-copy text selection.
- Add per-diagram Preview/Code state and controls at Warren markdown render
  call sites.
- Tune Warren Mermaid colors closer to Zed's theme mapping.

## Success criteria
- Rendered markdown links are clickable and URLs can be copied.
- Diagram blocks have their own Preview/Code toggle.
- Existing raw/rendered markdown toggle still works.
- `warren-ui` checks/tests pass.

## Risks
- Warren does not currently have Zed's context-menu UI stack, so the first
  copy-link behavior may need to be direct right-click copy rather than a
  visible popup menu.
