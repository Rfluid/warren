---
id: gpui-multiline-textinput
type: pattern
title: Multi-line soft-wrap editor on the custom gpui TextInput (mimic Zed, don't port it)
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
discovered: 2026-06-18
source_task: 2026-06-18-003-zed-like-multiline-agent-prompt-editor-in-warren-ui
source_refs: [crates/warren-ui/src/app/text_input.rs]
owner: "@rfluid"
confidence: medium
tags: [ui, gpui, text-input, zed]
---

# Multi-line soft-wrap editor on the custom gpui TextInput

## What
Zed's agent prompt editor (`agent_ui::message_editor`) is `Editor` in
`EditorMode::AutoHeight { min_lines, max_lines }` with `set_soft_wrap()` — built
on the full `editor` crate, which is NOT available to a crates.io `gpui` app.
Warren mimics the *experience* on its own `input.rs`-style element: `TextInput`
has a `multiline` mode rendered by `MultiLineTextElement`. gpui 0.2.2 ships all
the primitives needed, no `editor` crate:
- `Window::text_system().shape_text(text, size, runs, Some(wrap_width), None)`
  → one `WrappedLine` per logical line (split on `\n`), each with wrap boundaries.
- `WrappedLineLayout::{position_for_index, closest_index_for_position, size(lh)}`
  map byte-offset ↔ pixel-point within a logical line (y is in line-height units).
- `WrappedLine::paint(origin, line_height, TextAlign::Left, None, win, cx)`.
- `Window::with_content_mask(Some(ContentMask{bounds}), |w| ..)` clips scroll.

## Why it matters
Saves a future agent from trying to pull in Zed's `editor` crate (impossible
from crates.io gpui) OR from reinventing offset↔point math. The single editing
model (selection, word motion, clipboard, IME via `EntityInputHandler`) is shared
between single- and multi-line; only the `Element` (layout/paint/hit-test) differs.

## How to apply
- New long-text-to-agent field → `TextInput::multiline(cx, ph, min, max)`.
  Form fields stay `TextInput::new` (single-line). See [[ui-hands-off-to-user-terminal]].
- Two gotchas, both already solved in `text_input.rs`:
  1. Auto-height is one frame behind: request_layout reads the row count measured
     in the previous prepaint. Store the *clamped* count and only `cx.notify()`
     when it changes, else rows < min_lines re-notifies every frame. Width is
     height-independent so the count is stable across the relayout.
  2. While the placeholder is shown the cached layout reflects placeholder text
     (longer than ""). Clamp caret offsets to `content.len()` and early-return on
     empty content in mouse/up/down mapping, or slicing panics.
- Submit stays button-driven (approval-gated). For true Enter=send, add an
  `EventEmitter` Send event on `TextInput` and subscribe in `Warren`.
