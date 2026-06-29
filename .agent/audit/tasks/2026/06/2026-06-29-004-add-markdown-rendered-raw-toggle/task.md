---
id: 2026-06-29-004-add-markdown-rendered-raw-toggle
title: Add markdown rendered raw toggle
status: complete
agent: codex
started: 2026-06-29T15:20:27Z
ended: 2026-06-29T15:24:58Z
inputs:
  - brief_djllgopgae7g0
  - brief_djllfiamvgc40
outputs:
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-ui/src/app/state.rs
  - path: crates/warren-ui/src/app/markdown.rs
related_skills: []
followups:
  - Visual QA in a desktop GPUI session for positioning polish.
tags: [ui, markdown, gpui]
---

# Task: Add markdown rendered raw toggle

## Request
At each rendered markdown block, add a beautiful, well-placed toggle to switch
between rendered preview and raw markdown source.

## Context loaded
- Existing Warren UI markdown render sites in task details, Feed brief bodies,
  and workflow prompts.
- `AppState` view-state patterns for expanded markdown sections.
- Current markdown renderer source/raw selectable code support.
