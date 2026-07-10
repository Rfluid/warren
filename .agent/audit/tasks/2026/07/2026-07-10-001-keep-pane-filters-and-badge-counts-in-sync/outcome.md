---
task_id: 2026-07-10-001-keep-pane-filters-and-badge-counts-in-sync
result: completed
ended: 2026-07-10T19:15:30Z
---

# Outcome

## Result
Completed.

## What shipped
- Pane-tab badges for Approvals, Tasks, Feed, Workflows, and Schedules now count the same rows their panes render after status/read filters and search text are applied.
- Shared predicate helpers keep badge counts and pane rows from drifting.
- Searchable panes show an explicit `0` badge while an active filter/search has no matches.
- Existing in-memory filter/search ownership was preserved; switching tabs does not reset pane filters or search inputs.
- Focused unit tests cover combined status/search filtering and searchable predicate fields.

## What was learned
- The persistence requirement was already satisfied by long-lived `AppState` filter fields and `Warren` search `TextInput` entities; the missing behavior was isolated to the badge calculation.
- GPUI context reads for search entities must not escape through lazy tab iterators when later listeners are also created in the same render function.

## Follow-ups
- None.
