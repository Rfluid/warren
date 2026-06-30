---
task_id: 2026-06-30-003-add-zed-style-markdown-code-copy-buttons
result: completed
ended: 2026-06-30T19:11:23Z
---

# Outcome

## Result
Implemented.

## What shipped
- Markdown code blocks now have a Zed-style copy button.
- Copy button writes the exact code text to the clipboard.
- Button flips from copy icon to check icon for two seconds after copy.
- Buttons are hover-revealed via group hover opacity.
- Rendered graph previews include a source-copy button; graph Code mode uses the
  normal code block copy button.

## What was learned
- Zed's exact absolute top-right placement depends on helpers that are not
  exposed in Warren's GPUI crate version. Warren can match behavior and close
  visual placement via the code block header row.

## Follow-ups
- If Warren later adds/updates absolute positioning helpers, move the code copy
  button from the header row to Zed's exact top-right overlay placement.
