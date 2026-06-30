---
id: 2026-06-30-002-improve-markdown-links-and-diagram-controls
title: Improve markdown links and diagram controls
status: completed
agent: unknown
started: 2026-06-30T18:56:11Z
ended: 2026-06-30T19:08:00Z
inputs:
  - https://github.com/zed-industries/zed
outputs:
  - crates/warren-ui/src/app.rs
  - crates/warren-ui/src/app/markdown.rs
  - crates/warren-ui/src/app/selectable_text.rs
  - crates/warren-ui/src/app/state.rs
related_skills: []
followups: []
tags: []
---

# Task: Improve markdown links and diagram controls

## Request
Improve Warren markdown rendering after comparing with Zed: links should be
clickable and copyable, Mermaid diagrams should look closer to Zed, and each
rendered diagram should have a Preview/Code toggle.

## Context loaded
- Zed markdown preview link context menu:
  `/tmp/zed-industries-zed/crates/markdown_preview/src/markdown_preview_view.rs`
- Zed markdown element link click handling:
  `/tmp/zed-industries-zed/crates/markdown/src/markdown.rs`
- Zed Mermaid theme/render controls:
  `/tmp/zed-industries-zed/crates/markdown/src/mermaid.rs`
- Warren markdown/selectable text/app state files.
