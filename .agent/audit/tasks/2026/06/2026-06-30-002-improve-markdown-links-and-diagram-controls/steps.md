---
task_id: 2026-06-30-002-improve-markdown-links-and-diagram-controls
---

# Steps

- Cloned Zed to `/tmp/zed-industries-zed`.
- Read Zed's markdown preview context menu, which captures a link under the
  pointer and adds a `Copy Link` menu item.
- Read Zed's markdown element link click path, which maps pointer positions to
  rendered link source ranges and opens the destination URL on mouse up.
- Read Zed's Mermaid theme builder and diagram renderer; Zed renders Mermaid
  with theme colors from the active UI theme and adds an inline Preview/Code tab
  header.
- Extended Warren `Inline` data to preserve link destination ranges.
- Extended Warren selectable text to show a pointing-hand cursor on links, open
  links on left click, and copy link URLs on right click.
- Added `raw_markdown_diagrams` view state and per-diagram Preview/Code toggles.
- Adjusted Mermaid theme colors to use panel/surface/border mapping closer to
  Zed's theme structure.
- Verified with `cargo test -p warren-ui markdown::tests`,
  `cargo test -p warren-ui`, and `cargo check -p warren-ui`.
