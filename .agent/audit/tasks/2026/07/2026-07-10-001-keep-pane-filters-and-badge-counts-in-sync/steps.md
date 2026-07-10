---
task_id: 2026-07-10-001-keep-pane-filters-and-badge-counts-in-sync
---

# Steps

- Loaded repository conventions, memory index, task lifecycle, and the relevant pane/render state.
- Confirmed status/read filters live in `AppState` and search boxes are long-lived `Warren` entities; `set_pane` does not reset either, so tab-session persistence already has the correct ownership.
- Reproduced a borrow-check failure after making badge calculation read search entities: a lazy tab iterator retained `cx` while the refresh listener also needed it.
- Changed pane-tab construction to collect tab elements eagerly after computing live badge counts.
- Added shared row-matching helpers for approvals, tasks, feed briefs, workflows, and schedules, then reused those helpers from both row rendering and badge counting.
- Preserved hidden zero badges for unfiltered panes, but made searchable panes display `0` when an active filter or search has no matches.
- Added focused unit tests for combined status/search matching and the fields covered by pane predicates.
- Ran `cargo fmt --all`, `cargo test -p warren-ui`, `cargo clippy -p warren-ui --all-targets -- -D warnings`, and `git diff --check`.
- Ran `framework/scripts/doc-staleness.py`; it reported the existing repo baseline of `0 missing, 231 drift`, with broad stale source-ref metadata unrelated to this UI change.
