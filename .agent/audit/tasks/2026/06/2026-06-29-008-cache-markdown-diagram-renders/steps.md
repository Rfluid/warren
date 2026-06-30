---
task_id: 2026-06-29-008-cache-markdown-diagram-renders
status: current
---

# Steps

- Opened the task after the UI was reported slow when expanding the markdown
  fixture brief.
- Confirmed `render_fenced_code` calls diagram renderers synchronously from the
  GPUI markdown render path, which can repeat on re-render/scroll.
- Added a process-local diagram render cache keyed by diagram kind, source
  length, and source hash. The cache stores both SVG output and renderer errors.
- Updated `.agent/memory/patterns/markdown-diagram-cli-renderers.md` to make the
  caching requirement explicit for future diagram renderers.
