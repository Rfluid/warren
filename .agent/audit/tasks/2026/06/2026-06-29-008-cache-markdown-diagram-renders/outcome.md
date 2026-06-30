---
task_id: 2026-06-29-008-cache-markdown-diagram-renders
result: complete
ended: 2026-06-29T21:03:00Z
---

# Outcome

## Result
Complete.

## What Shipped
- Added an in-memory markdown diagram render cache in
  `crates/warren-ui/src/app/markdown.rs`.
- Cached values include both rendered SVGs and renderer errors, so missing
  tools such as `plantuml` or `vl2svg` are not repeatedly probed during scroll.
- DOT, PlantUML, Vega-Lite, and Mermaid all now go through the shared cached SVG
  path.
- Updated `.agent/memory/patterns/markdown-diagram-cli-renderers.md` to record
  that CLI-backed diagram rendering must be cached because markdown render runs
  during repaint/scroll.

## Verification
- `cargo fmt --check`
- `cargo check -p warren-ui`
