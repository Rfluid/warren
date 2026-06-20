---
id: gpui-selectable-readonly-text
type: pattern
title: Read-only selectable/copyable text in GPUI without an input (wrap StyledText)
status: current
version: 0.1.0
last_updated: 2026-06-20
last_verified: 2026-06-20
discovered: 2026-06-20
source_task: 2026-06-20-002-gpui-read-only-selectable-copyable-text-element
source_refs:
  - path: crates/warren-ui/src/app/selectable_text.rs
  - path: docs/engineering/ui-selectable-text.md
  - path: scripts/check-selectable-text.sh
owner: "@rfluid"
confidence: medium
tags: [ui, gpui, text, zed]
---

# Read-only selectable/copyable text in GPUI without an input

## What
To make a `div().child("…")` label selectable/copyable, do NOT convert it to the
editable `TextInput` (focusable, IME, caret, restructures the call site). Instead
use `app::selectable_text::SelectableText` — a leaf `Element` that **wraps GPUI
`StyledText`** and adds three things in `paint`: a drag-select gesture
(`TextLayout::index_for_position`), a painted highlight (one quad per visual row
via `position_for_index` + `line_height` + `bounds`), and copy-on-release
(`write_to_clipboard` + `write_to_primary` on Linux). Selection state lives in
`Window::with_element_state` as `Rc<Cell/RefCell>` cells shared into the
paint-time `on_mouse_event` listeners — no entity, no focus handle. This is the
shape GPUI's own `InteractiveText` uses; Zed selects markdown the same way
(paint over `RenderedText`, never an editor). Call via `sel(id, text)` /
`sel_muted` / `sel_faint`; color+size inherit from the parent `div`.

## Why it matters
The instinct (wrap in `TextInput`) is wrong and expensive: it steals focus,
needs an `Entity` per block (impossible for dynamic list rows), and reshapes the
layout. The real blocker for a hand-rolled element is height —
`request_layout` runs before bounds are known, so you can't wrap text yourself.
**Wrapping `StyledText` dodges this**: its `request_measured_layout` does wrap +
auto-height and hands you a `TextLayout` for hit-testing. This is the difference
between a 250-line element and reimplementing `text_input.rs`'s wrap math.
Contrast [[gpui-multiline-textinput]] (editable → entity-backed) and
[[zed-style-copy-block]] (a copy *button*, not in-place selection).

## How to apply
- Need copyable read-only text (agent messages, reasons, ids, details, errors)?
  → `sel`/`sel_muted`/`sel_faint`. Editable field → `TextInput`. Static chrome
  label → bare `.child("…")`. (Full table in `docs/engineering/ui-selectable-text.md`.)
- `id` must be unique among the parent's children; in lists use `("kind", ix)`.
- The funnel is grep-enforced: `scripts/check-selectable-text.sh` (CI + pre-pr)
  fails if `StyledText`/`InteractiveText` is constructed outside the module.
- Gotcha: copy-on-release overwrites the clipboard on any non-empty drag (no
  focus-bound Ctrl-C without making it focusable) — accepted + documented.
