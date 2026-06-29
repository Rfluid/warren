---
task_id: 2026-06-29-004-add-markdown-rendered-raw-toggle
last_updated: 2026-06-29T15:20:27Z
---

# Plan

## Approach
- Add pure UI state tracking which markdown blocks are in source/raw mode,
  keyed by surface + object id.
- Add a compact segmented Preview/Raw toggle rendered above each markdown body.
- Reuse Warren's selectable markdown/code primitives so raw text remains
  copyable and horizontally scrollable.
- Apply the helper to task details, Feed brief bodies, and workflow prompts.
- Run UI checks and tests.

## Success criteria
- Every current `markdown::render` call has a nearby rendered/raw toggle.
- Toggle state survives refreshes while the object id stays in view.
- Rendered mode keeps the existing expand/collapse behavior.
- Raw mode shows the original markdown source without parsing.
- `cargo check -p warren-ui` and `cargo test -p warren-ui` pass.

## Risks
- Avoid nested card styling; the toggle should sit inside existing cards as a
  small control row, not as another panel.
- Keep element ids stable and non-conflicting across panes.
