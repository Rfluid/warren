---
task_id: 2026-06-29-007-render-additional-markdown-diagram-fences
status: current
---

# Steps

- Loaded repo guidance, context, and markdown-rendering memory.
- Confirmed `crates/warren-ui/src/app/markdown.rs` only renders Mermaid as SVG;
  all other fenced code blocks fall through to `render_code`.
- Checked local renderer availability: `dot` is installed; `plantuml` and
  `vl2svg` are not on PATH. `npx -p vega-lite vl2svg --help` confirmed the
  Vega-Lite CLI supports stdin/stdout rendering.
- Added DOT, PlantUML, and Vega-Lite fenced-code detection in
  `crates/warren-ui/src/app/markdown.rs`, rendering each through local SVG CLI
  tools when available and falling back to selectable source with install/error
  notes when unavailable.
- Ran `cargo fmt --check` and `cargo check -p warren-ui`; both passed after
  formatting.
