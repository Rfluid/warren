---
task_id: 2026-06-30-001-fix-markdown-link-rendering
last_updated: 2026-06-30T18:42:53Z
---

# Plan

## Approach
- Inspect the markdown inline parser around link start/end handling.
- Fix end-tag handling so inline styles close only on their matching inline
  `TagEnd`, while paragraph/list/table-cell endings still terminate inline
  collection.
- Add regression coverage for link text followed by punctuation inside a list.

## Success criteria
- Link text remains visible and styled.
- Punctuation after a link stays in the same paragraph/list item.
- Existing markdown tests/checks pass.

## Risks
- Inline parser changes could affect emphasis/strong/strike nesting, so keep
  the change limited to `TagEnd` classification.
