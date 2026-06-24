---
task_id: 2026-06-24-001-agent-edit-queued-approval
result: success
ended: 2026-06-24T15:19:51Z
---

# Outcome

## Result
Shipped an in-place edit for **pending** approval requests across all three
surfaces. The agent can now revise a queued action it was told to change, while
the human gate stays intact.

## What shipped
- `approval::edit` (core) — Pending-only; replaces draft/payload/reason; actuator
  and state immutable.
- `Engine::edit_approval` wrapper.
- CLI `warren queue edit <ws> <id> [--draft] [--payload] [--reason]`.
- MCP `queue_edit` tool (allowed: not an approve/reject; stays pending).
- UI "Save" button in the Approvals draft editor (persist without sending).
- 3 core unit tests; docs `manuals/cli/queue.md` + `manuals/mcp.md` updated.

## What was learned
- The agent being barred from the queue is specifically about *approve/reject*
  (deciding), not about *editing*. Editing a request that stays Pending does not
  bypass the human gate, so it is a legitimate MCP capability — the dividing line
  is "does it change the decision/fire the actuator", not "does it touch the
  queue". The actuator field must stay immutable or the trust class could shift.

## Follow-ups
- None. (Could add a UI test if the project grows view-layer tests.)
