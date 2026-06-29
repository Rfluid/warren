---
task_id: 2026-06-29-003-improve-markdown-preview-rendering
last_updated: 2026-06-29T14:27:35Z
---

# Plan

## Approach
- Inspect Warren's current GPUI markdown renderer and the fixture brief created
  in `2026-06-29-002-markdown-graph-rendering-brief`.
- Compare against Zed's current markdown preview behavior for graph fences and
  layout handling, without copying GPL-licensed Zed renderer code into Warren.
- Add compatible Mermaid SVG rendering for fenced `mermaid` blocks, keep readable
  code fallbacks for other graph syntaxes, and remove clipping that crops wrapped
  markdown/table/code content.
- Build and run targeted checks.

## Success criteria
- Feed/task/workflow markdown still renders existing prose features.
- The `vendeai` graph fixture's Mermaid fences render as diagram blocks when the
  desktop UI is built.
- DOT/PlantUML/Vega-Lite fences remain readable and are not cropped.
- Collapsed markdown remains block-granular and stable.
- `cargo check -p warren-ui` passes.

## Risks
- Zed's own `mermaid_render` crate is GPL-licensed; copying it into this MIT
  workspace would be a licensing change, so use a compatible published renderer
  instead.
- GPUI SVG/image APIs may differ from Zed's monorepo APIs because Warren uses the
  published `gpui = 0.2.2` crate.
- Full Zed parity is larger than this patch; this pass targets the observed Feed
  brief failure and layout cropping.
