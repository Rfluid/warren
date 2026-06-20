---
id: 2026-06-20-002-gpui-read-only-selectable-copyable-text-element
title: GPUI read-only selectable copyable text element
status: done
agent: claude-opus-4-8
started: 2026-06-20T19:49:18Z
ended: 2026-06-20T20:10:00Z
inputs: []
outputs:
  - crates/warren-ui/src/app/selectable_text.rs
  - crates/warren-ui/src/app.rs
  - docs/engineering/ui-selectable-text.md
  - scripts/check-selectable-text.sh
related_skills: []
followups: []
tags: [ui, gpui, text, enforcement]
---

# Task: GPUI read-only selectable copyable text element

## Request
In GPUI we often can't select text to copy (e.g. markdown visualization, agent
message history). Research how Zed enables this, study the GPUI primitives, and
implement it in warren **without changing component type** (no `div` → input,
which would mess up the structure). Document the pattern in `docs/` and enforce
the code pattern.

## Context loaded
- `.agent/memory/patterns/{gpui-multiline-textinput,zed-style-copy-block}.md`
- `crates/warren-ui/src/app/text_input.rs` (existing custom GPUI text element + offset↔pixel math)
- Zed `crates/markdown/src/markdown.rs`, `crates/gpui/src/elements/text.rs` (selection on `RenderedText`/`InteractiveText`, not an editor)
- gpui 0.2.2 source (`with_element_state`, `insert_hitbox`, `StyledText`/`TextLayout`, `write_to_primary`)
