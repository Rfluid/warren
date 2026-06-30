---
task_id: 2026-06-29-007-render-additional-markdown-diagram-fences
result: complete
ended: 2026-06-29T20:52:00Z
---

# Outcome

## Result
Complete.

## What Shipped
- Warren UI markdown now recognizes `dot`/`graphviz`, `plantuml`/`puml`, and
  `vega-lite`/`vegalite`/`vl` fenced code blocks as renderable diagram blocks.
- DOT renders via `dot -Tsvg`; PlantUML renders via `plantuml -tsvg -pipe`;
  Vega-Lite renders via `vl2svg`.
- Rendered SVGs use the existing GPUI image path. Renderer failures or missing
  tools fall back to the original selectable code block with a visible note.
- Refreshed `docs/engineering/ui-selectable-text.md` verification date because
  it references the touched markdown renderer.
- Added memory entry
  `.agent/memory/patterns/markdown-diagram-cli-renderers.md`.

## Verification
- `cargo fmt --check`
- `cargo check -p warren-ui`
- `dot -Tsvg` smoke test returned SVG on this host.
- `npx -p vega-lite vl2svg` smoke test returned SVG; `vl2svg` is not currently
  installed globally/on PATH.
