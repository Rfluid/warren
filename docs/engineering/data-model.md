---
title: Warren — data model & persistence
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-types/src/lib.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [docs, data]
---

# Data model & persistence

## The rule

> Durable state lives in **SQLite** and is **git-synced as text**: serialized
> to diffable files and committed; the `.db` is rebuilt locally on pull
> (decision D1=b). Git is the sync transport across devices.
> The **only** ephemeral, rebuildable piece is the memory recall index.

This replaces the older "git durable / SQLite ephemeral" split. SQLite is now
the working store *and* durable, because we serialize it to text for git.

## SQLite (durable, git-synced as text)

Each workspace is a folder with a git remote. The DB holds:

- **Task list** (`Task`) — units of work and their state (`Open` / `InProgress`
  / `Done` / `Dropped`), whether born from a message, the human, or the agent.
- **Approval queue** (`ApprovalRequest`) — gated actuator calls; outward sends
  always land here as **drafts** the human edits before approving.
- **Schedules** — cron-like entries, next-run times.
- **Sensor cursors** — last-seen message id per binding, for incremental polls.
- **Workspace config** — sensor bindings, approval policy (secrets excluded).

### Sync as text (D1=b)

On commit, durable tables are serialized to diffable files (SQL dump /
per-row text) under the workspace folder and committed. On pull, the `.db` is
rebuilt from those files. This keeps git history human-readable and mergeable
across devices.

- **D2 — cadence:** auto-commit on milestones (task created/closed, approval
  resolved, outward send fired, config/memory change) **plus** a debounced
  10s-idle catch-all; auto-push after commit, debounced ~30s; auto-pull on
  start, on focus, and ~60s poll. All default-on, toggleable, plus manual
  Commit / Push / Pull buttons.
- **D3 — conflicts:** auto-pull halts on conflict and **surfaces the path**.
  The human resolves in their editor or with their agent. No silent
  last-write-wins.

## Files in git (also durable)

- **Audit** — per-task trail (`plan` / `steps` / `outcome`), same shape as
  `.agent/audit/`. Records exactly what warren did.
- **Memory** — facts, comms patterns, lessons as MD (diffable).
- **Agent contract** — `.agent/` + `AGENT.md` / `AGENTS.md` / `CLAUDE.md`.

## Ephemeral (rebuildable, gitignored)

- **Memory recall index** — derived from the MD memory for fast retrieval.
  Losing it loses no durable state; rebuilt on demand.

## Secrets

Never in git. Credentials live in a local store (`credentials/`, gitignored)
and are referenced from config by `CredentialRef.name`.

## Core types

See `crates/warren-types/src/lib.rs`: `Workspace`, `CredentialRef`,
`SensorBinding`, `SensorKind`, `SensorCursor`, `ApprovalPolicy`, `ApprovalRule`,
`ApprovalDecision`, `ApprovalRequest`, `ApprovalState`, `Task`, `TaskState`,
`Schedule`, `ScheduleSpec`, plus the `is_outward()` classifier that the approval
engine uses to enforce the always-gate-outward invariant.

The SQLite schema (per workspace) and the text serialization live in
`crates/warren-core/src/store.rs`; tables are `tasks`, `approvals`, `schedules`,
`cursors`, `config`, each exported to `state/<table>.json` on commit and rebuilt
on pull.
