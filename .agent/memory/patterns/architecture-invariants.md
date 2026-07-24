---
id: architecture-invariants
type: pattern
title: Warren's five non-negotiable architecture invariants
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
discovered: 2026-06-16
source_task: 2026-06-17-001-align-product-specs-to-user-flows
source_refs:
  - path: docs/engineering/architecture.md
  - path: .agent/context/conventions.md
  - path: docs/product/user-flows.md
owner: "@rfluid"
confidence: high
tags: [architecture, safety]
---

# Warren's five non-negotiable architecture invariants

## What
1. **Sensors never act** — observation code holds no actuator capability.
2. **No actuator fires without passing the approval queue** — trust is
   two-class: outward comms always `RequireHuman` (draft → human edit → approve
   → send on wire; never silent); internal work `Auto` by default, toggled per
   task.
3. **SQLite is durable, git-synced as text** — durable tables serialize to
   diffable files committed to the workspace; git is the cross-device transport.
   Only the memory recall index is ephemeral.
4. **Secrets never enter git** — reference credentials by `CredentialRef.name`.
5. **Workspace is the isolation boundary** — per-workspace config, sensors,
   policy, Claude credential/subscription, git remotes.

## Why it matters
These are the constraints that make the human-in-the-loop safety claim hold. A
hallucinating/compromised brain still can't send anything unapproved precisely
because sensors can't act and actuators gate. Violating any one quietly breaks
the security model.

## How to apply
Check any new code or design against all five before merging. If a feature
seems to need a violation (e.g. an internal actuator that auto-fires), the fix
is a policy entry (`ApprovalDecision::Auto` for that actuator), not a bypass.
Outward-comms actuators are the exception that *cannot* be set to `Auto`.
