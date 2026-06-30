---
task_id: 2026-06-30-003-add-zed-style-markdown-code-copy-buttons
last_updated: 2026-06-30T19:08:40Z
---

# Plan

## Approach
- Inspect Zed's `CopyButton` state/behavior and markdown placement.
- Add Warren's missing copy icon asset.
- Add a local markdown code copy button with hover reveal, clipboard write, and
  temporary copied/check state.
- Attach it to fenced code blocks, source-mode graph blocks, render-failure code
  blocks, and graph previews.

## Success criteria
- Code blocks expose a copy button.
- Clicking copies the exact rendered code block content.
- The icon flips to a check state briefly after copy.
- Existing markdown rendering tests/checks pass.

## Risks
- Warren's GPUI version does not expose Zed's `visible_on_hover` helper, so use
  group hover opacity to match the visible behavior.
