---
id: warren-context-menu-gap
type: pattern
title: Warren needs a context-menu primitive for Zed-style right-click menus
status: current
version: 0.1.0
last_updated: 2026-06-30
last_verified: 2026-06-30
discovered: 2026-06-30
source_task: 2026-06-30-002-improve-markdown-links-and-diagram-controls
source_refs:
  - path: crates/warren-ui/src/app/selectable_text.rs
  - path: crates/warren-ui/src/app/markdown.rs
owner: "@rfluid"
confidence: medium
tags: [gpui, ui, markdown]
supersedes: ~
---

# Warren needs a context-menu primitive for Zed-style right-click menus

## What
Zed's markdown preview uses reusable `right_click_menu`/`ContextMenu` UI
components to show entries such as `Copy Link`. Warren currently has GPUI click
handling and clipboard access, but no reusable in-app context-menu component.

## Why it matters
Feature work can implement direct right-click actions, but cannot faithfully
match visible Zed-style context menus without first adding a small menu
primitive.

## How to apply
When a UI asks for right-click entries, decide whether direct action is enough.
If a visible menu is required, build a reusable positioned menu component first
instead of one-off painting inside leaf elements.
