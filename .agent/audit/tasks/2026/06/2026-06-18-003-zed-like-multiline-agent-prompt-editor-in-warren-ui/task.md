---
id: 2026-06-18-003-zed-like-multiline-agent-prompt-editor-in-warren-ui
title: zed-like multiline agent prompt editor in warren-ui
status: done
agent: claude-code (opus-4.8)
started: 2026-06-18T19:42:01Z
ended: 2026-06-18T19:55:00Z
inputs: [crates/warren-ui/src/app/text_input.rs, crates/warren-ui/src/app.rs]
outputs: [crates/warren-ui/src/app/text_input.rs, crates/warren-ui/src/app.rs]
related_skills: []
followups: [wire Enter-to-submit via EventEmitter if button-only submit feels non-Zed]
tags: [ui, gpui, text-input, agent-prompt]
---

# Task: zed-like multiline agent prompt editor in warren-ui

## Request
Improve the prompts in `crates/warren-ui/` passed to the warren agent — a more
Zed-like (GPUI) experience for writing long texts. Fetch Zed's agent tab prompt
editor and mimic that prompt-writing in warren.

## Context loaded
- `crates/warren-ui/src/app/text_input.rs` — single-line `TextInput` (adapted
  from GPUI's `input.rs` example).
- `crates/warren-ui/src/app.rs` — the views; `draft_editor`, `task_detail`,
  `sched_command` are the long-text-to-agent fields.
- Zed `crates/agent_ui/src/message_editor.rs` — its prompt editor is an
  `EditorMode::AutoHeight { min_lines: 1, max_lines: None }`, soft-wrapped,
  built on the full `Editor` crate (not portable to a crates.io GPUI app).
- gpui 0.2.2 text APIs: `TextSystem::shape_text` → `WrappedLine`,
  `WrappedLineLayout::{position_for_index, closest_index_for_position, size}`,
  `WrappedLine::paint`, `Window::with_content_mask`.
