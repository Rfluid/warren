---
task_id: 2026-07-10-001-keep-pane-filters-and-badge-counts-in-sync
last_updated: 2026-07-10T19:15:30Z
---

# Plan

## Approach
- Make pane badge calculation mirror the filters used by the five searchable panes.
- Materialize pane-tab elements before rendering later top-bar listeners so GPUI's context borrow does not escape through a lazy iterator.
- Preserve zero as a visible result while a pane filter/search is active.
- Confirm the existing long-lived `AppState` filters and `TextInput` entities are not reset by `set_pane`.
- Run formatting, focused tests/checks, clippy, and documentation staleness checks.

## Success criteria
- Approvals, Tasks, Feed, Workflows, and Schedules counts match their visible rows.
- Search edits trigger a root render and immediately refresh tab counts.
- Returning to a pane shows the prior status/read filter and search text.
- `warren-ui` builds and its tests/clippy pass.

## Risks
- Duplicating pane predicates can drift from row rendering; keep the count predicates structurally identical and cover shared matching helpers where practical.
- GPUI entity reads and listener creation both borrow the render context; tab construction must end its borrow before later listeners are created.
