---
task_id: 2026-06-18-003-zed-like-multiline-agent-prompt-editor-in-warren-ui
---

# Steps

1. Read warren-ui: `text_input.rs` is single-line (newlines collapsed on paste,
   horizontal scroll, one `ShapedLine`). Long-text-to-agent fields = `draft_editor`,
   `task_detail`, `sched_command`.
2. Fetched Zed `agent_ui/src/message_editor.rs`: it's `Editor::new` with
   `EditorMode::AutoHeight { min_lines: 1, max_lines: None }`, `set_soft_wrap()`,
   buffer font, `text()` read on submit. Built on the full `editor` crate → not
   portable to a crates.io gpui (0.2.2) app. Decision: mimic the behavior, not port.
3. Inspected gpui 0.2.2 source for the needed text APIs: `shape_text` returns one
   `WrappedLine` per logical line (split on `\n`), each with wrap boundaries;
   `WrappedLineLayout::position_for_index` / `closest_index_for_position` /
   `size(line_height)` map offsets↔points; `WrappedLine::paint(origin, lh, align,
   bounds, ..)`; `Window::with_content_mask` for clipping. Confirmed re-exports.
4. Implemented `multiline` mode in `TextInput`: new ctor `TextInput::multiline`,
   new actions (Up/Down/SelectUp/SelectDown/Newline), keybindings (up/down/
   shift-up/down, enter/shift-enter), `MultiLineTextElement` (request_layout from
   cached row count; prepaint shapes wrapped text, computes line starts/tops,
   caret + multi-row selection quads, vertical scroll; paint clips + draws).
   Shared editing model (word motion, clipboard, IME) reused unchanged.
5. Edge cases handled: home/end become logical-line-aware in multiline; paste
   preserves `\n` in multiline only; placeholder caret stays at offset 0.
6. Fixed a per-frame re-notify loop: store the *clamped* row count and compare
   against it (rows < min_lines otherwise made `changed` true every frame).
7. `cargo build -p warren-ui` clean; `--no-default-features` (text fallback)
   clean; `cargo clippy -p warren-ui` no warnings.
