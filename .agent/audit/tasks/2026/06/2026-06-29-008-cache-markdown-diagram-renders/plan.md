---
task_id: 2026-06-29-008-cache-markdown-diagram-renders
status: current
---

# Plan

## Approach
- Confirm the markdown diagram renderer is spawning external processes during UI
  render.
- Add an in-memory cache for rendered SVGs and renderer errors, keyed by diagram
  kind plus source content.
- Keep fallback behavior unchanged when a renderer is missing or returns an
  error.
- Verify formatting and `warren-ui` build.

## Success Criteria
- Expanding a brief may render each unique diagram once, but scrolling/repaint
  does not repeatedly spawn `dot`, `plantuml`, or `vl2svg`.
- Cached renderer failures also avoid repeated missing-tool process attempts.
- `cargo fmt --check` and `cargo check -p warren-ui` pass.
