---
task_id: 2026-06-18-003-zed-like-multiline-agent-prompt-editor-in-warren-ui
last_updated: 2026-06-18T19:55:00Z
---

# Plan

## Approach
- Zed's `Editor` is too heavy to port. Mimic the *experience* on top of the
  existing custom `TextInput` element instead.
- Add a `multiline` mode to `TextInput` (one editing model, two render paths):
  - soft-wrap via `TextSystem::shape_text(.., Some(width), ..)` → `WrappedLine`s.
  - auto-height: request_layout uses the row count measured on the previous
    paint, clamped to `[min_lines, max_lines]`; scroll vertically past max.
  - row-wise caret motion (up/down/select-up/down) via cached wrapped layout.
  - multi-row selection (start row → full middle rows → end row).
  - Enter inserts `\n` (single-line ignores it → bubbles up); paste keeps `\n`.
  - clip painting with `with_content_mask` so scrolled rows don't bleed.
- Point the long-text fields at it: `draft_editor` (4..16), `task_detail`
  (3..10), `sched_command` (2..8). Leave every other form field single-line.

## Success criteria
- `cargo build -p warren-ui` (desktop) and `--no-default-features` both clean,
  no warnings/clippy.
- Single-line fields unchanged; multi-line fields wrap, grow, scroll, navigate.

## Risks
- Auto-height feedback loop (re-notify every frame). Mitigated: store the
  *clamped* row count and only notify when it changes; width is height-independent
  so the row count is stable across the relayout.
- Caret offset escaping content while the placeholder layout is cached.
  Mitigated: `index_for_mouse_position` early-returns 0 on empty content;
  `offset_for_point` clamps to `content.len()`; up/down bail on empty content.
