---
task_id: 2026-06-29-007-render-additional-markdown-diagram-fences
status: current
---

# Plan

## Approach
- Confirm current markdown renderer behavior for fenced `dot`, `plantuml`, and
  `vega-lite` blocks.
- Add renderer hooks that convert supported fences to SVG images through local
  command-line renderers.
- Preserve source fallback with visible failure/install notes when a renderer is
  missing or invalid input is provided.
- Verify with formatting and targeted builds.

## Success Criteria
- `dot` fences render via Graphviz `dot -Tsvg` when `dot` is on PATH.
- `plantuml` fences render via `plantuml -tsvg -pipe` when `plantuml` is on PATH.
- `vega-lite` fences render via `vl2svg` when `vl2svg` is on PATH.
- Missing tools do not break the UI; they show the original code and a useful
  install hint.
