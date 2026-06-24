---
id: destructive-op-mcp-parity
type: pattern
title: Internal destructive ops belong on MCP too; only outward acts are barred from the agent
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
discovered: 2026-06-18
source_task: 2026-06-18-002-add-ui-delete-task-across-surfaces
source_refs:
  - path: crates/warren-mcp/src/tools.rs
  - path: crates/warren-core/src/approval.rs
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

Even operating *on the approval queue itself* can be MCP-safe. `queue_edit`
(2026-06-24) lets the agent revise a still-**Pending** request's draft/payload/
reason: it never changes state or actuator, so the request still needs a human
→ no gate bypass. The dividing line is "does it decide / fire the act", not
"does it touch the queue". (Keep the actuator field immutable on edit, or the
trust class via `decide` could shift.)

## How to apply
New op destructive? Ask: does it send on a wire / approve-reject / cross
workspaces? If no → expose on MCP like any other (precedent: `schedule_remove`,
`task_delete`, `queue_edit`). If yes → omit from MCP and justify in code + docs.
