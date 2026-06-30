---
id: pulldown-tight-list-inline-events
type: lesson
title: Tight list items can emit inline events without paragraphs
status: current
version: 0.1.0
last_updated: 2026-06-30
last_verified: 2026-06-30
discovered: 2026-06-30
source_task: 2026-06-30-001-fix-markdown-link-rendering
source_refs:
  - path: crates/warren-ui/src/app/markdown.rs
owner: "@rfluid"
confidence: high
tags: [markdown, pulldown-cmark, gpui]
supersedes: ~
---

# Tight list items can emit inline events without paragraphs

## What
`pulldown-cmark` tight list items can emit `Text`, `Start(Link)`, `End(Link)`,
and other inline events directly under `Start(Item)` without wrapping them in
`Start(Paragraph)`.

## Why it matters
A parser path that only handles plain loose text will stop at inline containers
inside tight lists, making link text disappear and leaving trailing punctuation
to render as a separate fragment.

## How to apply
When changing Warren markdown parsing, keep the paragraph inline collector and
the loose/tight-list inline collector behavior aligned for inline tags such as
link, emphasis, strong, strike, and image alt text.
