---
task_id: 2026-06-30-001-fix-markdown-link-rendering
result: completed
ended: 2026-06-30T18:46:08Z
---

# Outcome

## Result
Fixed.

## What shipped
- Tight list items now keep inline links and trailing punctuation in the same
  rendered line/item.
- Normal and loose inline parsing now distinguish inline `TagEnd`s from
  container endings.
- Link highlight runs use accent color without underline styling.
- Added regression tests for link punctuation in a list item and nested lists
  with link plus inline code.

## What was learned
- `pulldown-cmark` tight list items can emit inline events directly under
  `Start(Item)` without a paragraph wrapper. Warren's loose inline collector
  must handle inline tags, not only plain text/code.

## Follow-ups
- None.
