---
task_id: 2026-06-18-003-zed-like-multiline-agent-prompt-editor-in-warren-ui
result: success
ended: 2026-06-18T19:55:00Z
---

# Outcome

## Result
success

## What shipped
- `crates/warren-ui/src/app/text_input.rs`: a `multiline` mode for `TextInput`
  plus a new `MultiLineTextElement`. Soft-wrap, auto-height (`min_lines`..
  `max_lines`, then vertical scroll), up/down row motion + shift-selection,
  logical-line home/end, multi-row selection rendering, Enter→newline,
  newline-preserving paste, content-mask clipping. Single-line path untouched.
- `crates/warren-ui/src/app.rs`: `draft_editor` (4..16), `task_detail` (3..10),
  `sched_command` (2..8) now use `TextInput::multiline`.

## What was learned
- Zed's agent prompt editor is the full `editor` crate — not portable to a
  crates.io gpui app; the realistic move is to mimic AutoHeight + soft-wrap on
  the GPUI `input.rs`-style custom element. See memory pattern
  `gpui-multiline-textinput`.
- gpui 0.2.2 ships everything needed for a wrapped multiline editor without the
  editor crate: `shape_text` + `WrappedLineLayout` offset↔point mapping +
  `with_content_mask`.

## Follow-ups
- Submit is still button-driven (Approve/Send/Create). If a true Zed feel is
  wanted (Enter=send, Shift-Enter=newline), add an `EventEmitter` Send event on
  `TextInput` and subscribe in `Warren`. Deliberately deferred — warren's model
  is approval-gated buttons, not chat turns.
