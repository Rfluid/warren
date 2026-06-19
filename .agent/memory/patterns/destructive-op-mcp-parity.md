---
id: destructive-op-mcp-parity
type: pattern
title: Internal destructive ops belong on MCP too; only outward acts are barred from the agent
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
discovered: 2026-06-18
source_task: 2026-06-18-002-add-ui-delete-task-across-surfaces
source_refs:
  - path: crates/warren-mcp/src/tools.rs
  - path: .agent/context/conventions.md
owner: "@rfluid"
confidence: high
tags: [parity, mcp, conventions]
supersedes: ~
---

# Internal destructive ops belong on MCP too; only outward acts are barred from the agent

## What
When adding a new operation, surface-parity (conventions.md) wants it on CLI +
UI + MCP. "Destructive" alone is not a reason to omit it from MCP. The bar is
invariant 2: the agent must never fire an **outward** act or bypass the human
gate. A purely internal destructive op (e.g. `task_delete`, `schedule_remove`)
touches only the local store — it is allowed on MCP.

## Why it matters
Silently omitting an op from MCP "because it's dangerous" breaks parity and
needs a justified code/doc comment per conventions. Knowing the real line
(outward-act vs internal) avoids both over-restricting the agent and
under-protecting the human gate.

## How to apply
New op destructive? Ask: does it send on a wire / approve-reject / cross
workspaces? If no → expose on MCP like any other (precedent: `schedule_remove`,
`task_delete`). If yes → omit from MCP and justify in code + docs.
