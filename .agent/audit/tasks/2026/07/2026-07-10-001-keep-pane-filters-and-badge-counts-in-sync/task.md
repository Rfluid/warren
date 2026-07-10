---
id: 2026-07-10-001-keep-pane-filters-and-badge-counts-in-sync
title: keep pane filters and badge counts in sync
status: completed
agent: codex
started: 2026-07-10T18:55:32Z
ended: 2026-07-10T19:15:30Z
inputs:
  - User report that pane-tab counts ignore live filters and searches
  - User requirement that pane filters survive tab switches for the app session
outputs:
  - crates/warren-ui/src/app/approvals.rs
  - crates/warren-ui/src/app/feed.rs
  - crates/warren-ui/src/app/schedules.rs
  - crates/warren-ui/src/app/shell.rs
  - crates/warren-ui/src/app/tasks.rs
  - crates/warren-ui/src/app/widgets.rs
  - crates/warren-ui/src/app/widgets_tests.rs
  - crates/warren-ui/src/app/workflows.rs
related_skills: []
followups: []
tags: []
---

# Task: keep pane filters and badge counts in sync

## Request
Update pane-selector counters when status/read filters or search text changes,
and retain each pane's filters while navigating between tabs during the app
session.

## Context loaded
- `.agent/context/repos.md`
- `.agent/context/conventions.md`
- `.agent/memory/INDEX.md`
- `framework/docs/task-lifecycle.md`
- Relevant UI modules under `crates/warren-ui/src/app/`
