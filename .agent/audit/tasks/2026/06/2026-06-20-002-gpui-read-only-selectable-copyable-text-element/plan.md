---
task_id: 2026-06-20-002-gpui-read-only-selectable-copyable-text-element
last_updated: 2026-06-20T20:10:00Z
---

# Plan

## Approach
- A new leaf `Element` `SelectableText` that wraps GPUI `StyledText` (so layout,
  soft-wrap, auto-height and glyph paint come free via `request_measured_layout`).
  Add only: drag-select gesture, painted highlight, copy-on-release.
- Selection state in per-element state keyed by `ElementId` (`with_element_state`),
  held as `Rc<…>` cells shared with the paint-phase mouse listeners — the same
  shape GPUI's own `InteractiveText` uses. No focus handle, no entity, no input.
- Call-site ergonomics: `sel(id, text)` + styled twins `sel_muted` / `sel_faint`
  mirroring the existing `muted` / `faint`, so converting a label is a one-word
  change with the surrounding `div` untouched.
- Convert the obvious copyable surfaces (approval reason/source/summary + draft,
  task detail, agent id·kind·command).
- Document in `docs/engineering/ui-selectable-text.md`; enforce via a grep guard
  (`scripts/check-selectable-text.sh`) wired into CI + `pre-pr.sh`.

## Success criteria
- Drag-select + copy works on read-only content without converting it to an input.
- `cargo fmt`/`clippy -D warnings`/`test` all green; guard passes.
- One sanctioned path; regression to raw `StyledText`/`InteractiveText` fails CI.

## Risks
- Height in `request_layout` before bounds are known → solved by delegating to
  `StyledText`'s measured layout rather than hand-rolling wrap math.
- Copy-on-release overwrites the clipboard on a drag → accepted + documented;
  only fires on a non-empty selection (a deliberate gesture).
- Per-element selection state → highlights don't clear across blocks; acceptable
  for short content, documented as a known limitation.
