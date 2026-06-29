---
task_id: 2026-06-29-003-improve-markdown-preview-rendering
result: complete
ended: 2026-06-29T14:38:31Z
---

# Outcome

## Result
Complete.

## What shipped
- Warren UI markdown now recognizes fenced code info strings and renders
  supported `mermaid` blocks as SVG diagram previews using the MIT
  `mermaid-rs-renderer` crate.
- Mermaid previews use a Warren dark-theme color mapping and remain inside a
  bordered markdown block; render failures fall back to the original selectable
  source code.
- Non-Mermaid graph fences such as `dot`, `plantuml`, and `vega-lite` now render
  as labeled source blocks instead of unlabeled plain code.
- Cropping fixes: markdown list bodies can shrink/wrap inside cards, code and
  diagram blocks have horizontal scroll containers, and table cells no longer
  force hidden overflow.
- Desktop-only dependency wiring keeps the text fallback build free of GPUI /
  Markdown preview renderer requirements.
- Added memory entry
  `.agent/memory/lessons/gpui-markdown-mermaid-svg.md`.

## What was learned
- Zed's current markdown preview renders Mermaid through its
  `crates/mermaid_render` crate, but that crate is GPL-licensed and tied to
  Zed-internal UI/theme types. Copying it into this MIT workspace would be a
  licensing change.
- GPUI 0.2.2 can display generated SVG by building `Image::from_bytes` with
  `ImageFormat::Svg` and passing it to `img(...)`; it does not expose Zed's
  monorepo-only `render_single_frame` helper.

## Follow-ups
- Full Zed parity would include async Mermaid caching, Preview/Code tabs, copy
  buttons, image links, footnotes/heading slugs, richer code highlighting, and
  possibly renderer support for DOT/PlantUML/Vega-Lite via additional engines.
- Visual QA in the desktop app against `vendeai` brief `brief_djllgopgae7g0`
  should be done on a machine/display session; compile and unit-test checks
  passed here.
