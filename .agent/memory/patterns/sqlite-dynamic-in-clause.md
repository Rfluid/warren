---
id: sqlite-dynamic-in-clause
type: pattern
title: Multi-value filters via dynamic SQLite IN-clause (params_from_iter)
status: current
version: 0.1.0
last_updated: 2026-06-26
last_verified: 2026-06-26
discovered: 2026-06-26
source_task: 2026-06-26-002-multi-select-tab-filters-ui-cli-mcp
source_refs:
  - path: crates/warren-core/src/store.rs
owner: "@rfluid"
confidence: medium
tags: [sqlite, rusqlite, store, filters]
---

# Multi-value filters via dynamic SQLite IN-clause (params_from_iter)

## What
For a "filter by N states" query, take `&[T]` (empty = no filter) instead of
`Option<T>`. Build the placeholders at runtime — `vec!["?"; n].join(", ")` →
`state IN (?, …)` — and bind with `rusqlite::params_from_iter` over a
`Vec<rusqlite::types::Value>` (mix text + the trailing `LIMIT`/`OFFSET` ints).
See `list_tasks_page` / `count_tasks` in `store.rs`.

## Why it matters
- "All = empty collection" is the clean model end-to-end: UI multi-select pills,
  CLI repeatable `--state`, MCP `state` array all collapse to the same `&[T]`.
- Gotcha: `query_map(...)` returns an iterator borrowing `stmt`; bind it to a
  local (`let v = stmt.query_map(...)?.collect()?; v`) before the block ends or
  you hit E0597 (temporary dropped while borrowed).

## How to apply
Any store read that grows from single-value to multi-value filtering: switch the
param to `&[T]`, branch on `is_empty()` for the unfiltered fast path, else build
the IN-clause. Don't reach for a query builder — this is enough.
