---
id: 2026-06-29-003-improve-markdown-preview-rendering
title: Improve markdown preview rendering
status: complete
agent: codex
started: 2026-06-29T14:27:35Z
ended: 2026-06-29T14:38:31Z
inputs:
  - brief_djllgopgae7g0
  - brief_djllfiamvgc40
outputs:
  - path: Cargo.toml
  - path: Cargo.lock
  - path: crates/warren-ui/Cargo.toml
  - path: crates/warren-ui/src/app/markdown.rs
  - path: .agent/memory/lessons/gpui-markdown-mermaid-svg.md
related_skills: []
followups:
  - Visual QA in desktop session against vendeai graph fixture brief.
tags: [ui, markdown, feed, gpui]
---

# Task: Improve markdown preview rendering

## Request
Improve Warren markdown rendering based on Zed's markdown preview, especially
graphics/diagram support for Feed briefs like `brief_djllgopgae7g0` in
workspace `vendeai`, and fix markdown cropping observed in
`brief_djllfiamvgc40`.

## Context loaded
- Root `AGENTS.md` plus `/home/rfluid/.codex/RTK.md`.
- `docs/README.md`, `docs/product/vision.md`,
  `docs/engineering/architecture.md`, `docs/planning/roadmap.md`,
  `docs/planning/open-questions.md`.
- `.agent/context/repos.md`, `.agent/context/conventions.md`,
  `.agent/memory/INDEX.md`.
- Existing fixture audit task
  `2026-06-29-002-markdown-graph-rendering-brief`.
