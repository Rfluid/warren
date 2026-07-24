---
id: warren-product-model
type: fact
title: Warren's pinned product model (two-class trust, task list, git-as-sync)
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
discovered: 2026-06-17
source_task: 2026-06-17-001-align-product-specs-to-user-flows
source_refs:
  - path: docs/product/user-flows.md
  - path: crates/warren-types/src/lib.rs
owner: "@rfluid"
confidence: high
tags: [product, user-flows, trust, persistence]
supersedes: ~
---

# Warren's pinned product model (two-class trust, task list, git-as-sync)

## What
The product source of truth is `docs/product/user-flows.md`. Load-bearing decisions:
- **Two-class trust** — *outward comms* (whatsapp/discord send) always
  `RequireHuman`: brain drafts → human edits exact text → approve → warren sends
  on the wire (never silent). *Internal work* (repo/file/task/memory) is `Auto`
  by default, toggled to require-approval per task.
- **Task list** — `Task` (+`TaskState`: Open/InProgress/Done/Dropped) replaces
  the old `ProposedTask`/todo. Born from a message, the human, or the agent;
  tackled by warren or by the human.
- **SQLite durable, git-synced as text** (D1=b) — durable tables serialize to
  diffable files committed to the workspace folder; `.db` rebuilds on pull. Git
  is the cross-device transport. Auto commit/push/pull default-on + manual
  buttons; conflicts halt pull and surface the path (D3). Only the memory recall
  index is ephemeral.
- **Agent-agnostic** workspace (`.agent/` + AGENT/AGENTS/CLAUDE.md); UI/CLI/agent
  parity; **cloud-split** is structural (location-agnostic API boundary) but v1
  is all-local.

## Why it matters
These reverse two bootstrap-era assumptions (global `RequireHuman` default;
SQLite ephemeral). Any new design or code must follow the new model or it
re-introduces the contradiction the reconciliation just removed.

## How to apply
Before designing core/runner/scheduler/UI behavior, check it against this. When
in doubt on trust, ask "is this an outward send?" → always gate. When persisting
durable state, write it so it serializes to text for git. See also
[[architecture-invariants]].
</content>
