---
task_id: 2026-06-29-003-improve-markdown-preview-rendering
---

# Steps

<chronological log of decisions, dead ends, key actions>
- Loaded repo instructions, project docs, context, and memory index.
- Found existing fixture task `2026-06-29-002-markdown-graph-rendering-brief`,
  which created `brief_djllgopgae7g0` in workspace `vendeai` with Mermaid,
  DOT, PlantUML, Vega-Lite, table, link, inline-code, and nested-list coverage.
- Inspected `crates/warren-ui/src/app/markdown.rs`; current renderer parses
  common blocks but treats every fenced graph block as code and uses hidden
  overflow in table cells.
- Inspected current Zed markdown sources from `github.com/zed-industries/zed`:
  Zed detects supported `mermaid` fenced code blocks, renders them to SVG, and
  falls back to source code; code blocks are scrollable/wrappable and tables use
  grid cells.
- Checked licensing: Warren is MIT; Zed's `mermaid_render` crate is GPL, so this
  task should not copy it into Warren.
- Checked published renderer options; `mermaid-rs-renderer = 0.2.2` is MIT and
  exposes `render_with_options`/`render_svg` for SVG output.
- Added optional desktop dependency `mermaid-rs-renderer` and wired it into the
  `warren-ui` desktop feature.
- Extended `markdown.rs` to keep fenced code info strings, enable smart
  punctuation, render supported `mermaid` fences as SVG images, and fall back to
  labeled selectable code on unsupported or failed renders.
- Fixed likely clipping paths by making list bodies shrinkable with `min_w_0`,
  making code/diagram blocks horizontally scrollable with stable element ids,
  and removing hidden overflow from table cells.
- Reverted an incidental `cargo fmt` change to an unrelated existing
  `crates/warren-cli/src/main.rs` import.
- Verification passed:
  - `cargo check -p warren-ui`
  - `cargo check --workspace`
  - `cargo check -p warren-ui --no-default-features`
  - `cargo test -p warren-ui`
