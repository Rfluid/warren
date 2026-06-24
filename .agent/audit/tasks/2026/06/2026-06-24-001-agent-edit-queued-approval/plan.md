---
task_id: 2026-06-24-001-agent-edit-queued-approval
last_updated: 2026-06-24T15:19:51Z
---

# Plan

## Approach
Add an `edit` operation on a still-**Pending** `ApprovalRequest`. Editable:
`draft`, `payload`, `reason`. NOT editable: `actuator` (changing it changes the
trust class via `decide`) and `state` (stays Pending).

Editing keeps the request Pending, so it still needs human approval → not a gate
bypass → MCP may expose it (invariant 2 holds: agent still cannot approve/reject/
send).

Surface parity (conventions.md): Engine `edit_approval` → CLI `queue edit` →
MCP `queue_edit` → UI "Save" button (persist draft edit without approving).

## Success criteria
- Pending request edits in place, stays Pending; omitted fields untouched.
- Editing a non-Pending request errors (`ApprovalNotPending`); unknown id errors.
- Core unit tests cover all three; `cargo test` + `clippy` clean.

## Risks
- Letting the agent touch the queue could look like a gate bypass — mitigated by
  forbidding actuator/state edits and keeping it Pending.
