---
title: Warren — data model & persistence
status: current
version: 0.2.0
last_updated: 2026-06-21
last_verified: 2026-06-21
source_refs:
  - path: crates/warren-types/src/lib.rs
  - path: crates/warren-core/src/store.rs
  - path: docs/engineering/mcp-proxy.md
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
- **Feed** (`Brief`) — read-only digests the agent posts for the human to *read*
  (metrics recaps, summaries); no action, never gated, only a read/unread flag
  (`read_at`). The third agent-output class beside tasks and approvals — see
  [`feed.md`](feed.md).
- **Approval queue** (`ApprovalRequest`) — gated actuator calls; outward sends
  always land here as **drafts** the human edits before approving. `actuator` is a
  string: built-ins (`git.commit`, `*.send`, …) **or** a wrapped MCP tool
  `mcp:<server>.<tool>` (see [`mcp-proxy.md`](mcp-proxy.md)).
- **Workflows** (`Workflow`) — named, reusable agent prompts (`command` + agent
  `args`); runnable on demand or referenced by a schedule.
- **Schedules** (`Schedule`) — cron-like entries (next-run times) that run a
  workflow by `workflow_id`.
- **Workspace config** — registered **MCP servers** (`McpServer` + `WrapPolicy`),
  approval policy (secrets excluded).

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
`ApprovalPolicy`, `ApprovalRule`, `ApprovalDecision`, `ApprovalRequest`,
`ApprovalState`, `Task`, `TaskState`, `Brief`, `Workflow`, `Schedule`,
`ScheduleSpec`, plus the `is_outward()` classifier that the approval engine uses
to enforce the always-gate-outward invariant.

The SQLite schema (per workspace) and the text serialization live in
`crates/warren-core/src/store.rs`; tables are `tasks`, `feed`, `approvals`,
`workflows`, `schedules`, `cursors`, `config`, each exported to
`state/<table>.json` on commit
and rebuilt on pull. Opening a pre-workflows store migrates each legacy schedule
(which carried an inline `command`) into a workflow + a `workflow_id` reference.

## MCP servers (the proxy gate)

The sensor/actuator re-architecture ([`mcp-proxy.md`](mcp-proxy.md)) adds, in the
workspace registry (machine-local, not git-synced):

- **`McpServer`** `{ id, command, args, env, wrap }` — an upstream MCP that warren
  fronts via the proxy.
- **`WrapPolicy`** `{ approval_tools: Vec<String>, read_tools, scope: Value }` — which
  tools must pass the gate, which pass through, and the fine-grained scope warren
  enforces.

`ApprovalRequest` gains:
- `actuator` may be `mcp:<server>.<tool>` (executed on approve by core re-spawning the
  upstream MCP).
- `feedback: Option<String>` — reject-with-feedback text surfaced back to the agent.

## Deprecated (being removed)

`SensorKind`, `SensorBinding`, `SensorCursor`, and the in-process `Sensor` trait /
`cursors` table are **deprecated** in favor of wrapped MCP servers. The enum-locked
platform list goes away — any "good" MCP works (criteria in `manuals/mcp-servers.md`).
Migration: existing bindings map to an `McpServer` + `WrapPolicy` per platform.
