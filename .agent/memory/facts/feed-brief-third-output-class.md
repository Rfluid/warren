---
id: feed-brief-third-output-class
type: fact
title: Warren has three agent-output classes — Task (do), Approval (send), Brief (read)
status: current
version: 0.1.0
last_updated: 2026-06-21
last_verified: 2026-06-21
discovered: 2026-06-21
source_task: 2026-06-21-002-implement-feed-of-briefs-read-only-agent-digests
source_refs:
  - path: docs/engineering/feed.md
  - path: crates/warren-types/src/lib.rs
owner: "@rfluid"
confidence: high
tags: [product, feed, brief, architecture]
supersedes: ~
---

# Warren has three agent-output classes — Task (do), Approval (send), Brief (read)

## What
What the agent produces falls into exactly three durable classes, each with its
own type, table, and surface:
- **Task** — actionable work (lifecycle `Open→InProgress→Done→Dropped`); per-task
  trust gate.
- **Approval** (`ApprovalRequest`) — a gated outward/destructive actuator call;
  outward sends ALWAYS gate (`is_outward`).
- **Brief** (the **Feed**) — a read-only digest for the human to *read* (recaps,
  metrics summaries); no action, never gated, only a `read_at` flag.

Posting a brief (`feed_post`) is internal/auto and can never become an outward
send. See [[warren-product-model]] and [[architecture-invariants]].

## Why it matters
When designing a new agent capability, classify it first: is it work to *do*, a
thing to *send*, or material to *read*? Cramming a "read" feature into Tasks
pollutes the action queue and overloads its state machine — which is exactly why
Brief is its own type, not a `TaskState`. Misclassifying a "send" as internal
would breach the always-gate-outward invariant.

## How to apply
New feature that surfaces information the agent gathered (analysis, digest,
report) → it's a **Brief**, post via the Feed; don't make a Task. New feature
that emits anything off the machine → it's an **Approval**, must gate. To add a
durable multi-surface record, mirror the `Task`/`Brief` plumbing 1:1: type →
`store` table + text export/import → `engine` CRUD → MCP tool → CLI → UI pane,
and put internal destructive ops (incl. delete) on MCP too ([[destructive-op-mcp-parity]]).
A brand-new table is additive (`CREATE TABLE IF NOT EXISTS` + a new
`state/<t>.json` read in `import_text`) — no migration, unlike reshaping an
existing table ([[git-text-state-migration-burden]]).
