---
id: git-text-state-migration-burden
type: lesson
title: Schema migrations live at the git-text layer, not just the SQLite DB
status: current
version: 0.1.0
last_updated: 2026-06-21
last_verified: 2026-06-21
discovered: 2026-06-21
source_task: 2026-06-21-001-schedules-run-workflows
source_refs:
  - path: crates/warren-core/src/store.rs
owner: "@rfluid"
confidence: high
tags: [store, migration, sqlite, git-sync]
supersedes: ~
---

# Schema migrations live at the git-text layer, not just the SQLite DB

## What
Warren's durable state is **git-synced text** (`state/*.json`); the SQLite `.db`
is a rebuildable working copy (`import_text` on fresh checkout). So a data-model
change needs migration in **two** places: (1) `migrate_legacy_schedules` for an
existing working DB, and (2) `import_text` for old git-text that predates the
change. For (2), read the legacy file as raw `serde_json::Value` (not the new
typed struct, which would fail on missing/renamed fields) and synthesize the new
shape on insert.

## Why it matters
A DB-only migration silently loses data on any teammate who pulls an old
`state/schedules.json` — the typed `read_json::<Schedule>` would error or drop
the old `command`/`args`. The text layer is the source of truth across devices.

## How to apply
When changing a durable type's fields: rebuild the SQLite table if a column must
be dropped/made NOT NULL (SQLite can't alter that in place — `CREATE _v2` → copy
→ `DROP` → `RENAME`, guarded by a `pragma_table_info` check for idempotency), AND
update `import_text` to read the old JSON shape raw and convert. Add one test per
path (DB-legacy + text-legacy). See [[sqlite-sys-pin-stable-rust]].
