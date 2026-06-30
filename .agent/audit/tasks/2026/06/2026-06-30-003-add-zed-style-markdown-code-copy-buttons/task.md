---
id: 2026-06-30-003-add-zed-style-markdown-code-copy-buttons
title: Add Zed-style markdown code copy buttons
status: completed
agent: unknown
started: 2026-06-30T19:08:40Z
ended: 2026-06-30T19:11:23Z
inputs:
  - /tmp/zed-industries-zed/crates/ui/src/components/button/copy_button.rs
  - /tmp/zed-industries-zed/crates/markdown/src/markdown.rs
  - /tmp/zed-industries-zed/crates/markdown/src/mermaid.rs
outputs:
  - crates/warren-ui/src/app/markdown.rs
  - crates/warren-ui/assets/icons/copy.svg
related_skills: []
followups: []
tags: []
---

# Task: Add Zed-style markdown code copy buttons

## Request
Use the same Zed-style copy button behavior for markdown code blocks.

## Context loaded
- Zed `CopyButton` component.
- Zed markdown code-block copy placement.
- Zed Mermaid diagram copy placement.
- Warren markdown renderer.
