---
id: markdown-diagram-cli-renderers
type: pattern
title: Markdown diagram fences render through local CLI SVG tools
status: current
version: 0.1.0
last_updated: 2026-06-29
last_verified: 2026-06-29
discovered: 2026-06-29
source_task: 2026-06-29-008-cache-markdown-diagram-renders
source_refs:
  - path: crates/warren-ui/src/app/markdown.rs
owner: "@rfluid"
confidence: medium
tags: [gpui, markdown, diagrams, ui]
supersedes: ~
---

# Markdown diagram fences render through local CLI SVG tools

## What
Warren's GPUI markdown renderer handles Mermaid in-process, but DOT, PlantUML,
and Vega-Lite fences render by piping source to local CLI tools that return SVG:
`dot -Tsvg`, `plantuml -tsvg -pipe`, and `vl2svg`. Diagram render results and
errors are cached by diagram kind plus source content because markdown rendering
runs during normal UI repaint/scroll.

## Why it matters
Those renderers are runtime dependencies, not Cargo dependencies. Missing tools
must degrade to selectable source with a clear install hint instead of breaking
the Feed/task/workflow markdown surface, and both successes and failures must be
cached so scrolling does not repeatedly spawn external commands.

## How to apply
When adding or debugging diagram markdown, first check the fence info string and
then verify the matching CLI is on PATH. Keep any new diagram renderer on the
same SVG-image path, preserve source fallback, and route renderer output through
the shared cache before building GPUI elements.
