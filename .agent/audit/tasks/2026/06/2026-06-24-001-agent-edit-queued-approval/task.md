---
id: 2026-06-24-001-agent-edit-queued-approval
title: agent edit queued approval
status: done
agent: claude-opus-4-8
started: 2026-06-24T15:19:51Z
ended: 2026-06-24T15:19:51Z
inputs: []
outputs:
  - crates/warren-core/src/approval.rs
  - crates/warren-core/src/engine.rs
  - crates/warren-cli/src/main.rs
  - crates/warren-mcp/src/tools.rs
  - crates/warren-ui/src/app/state.rs
  - crates/warren-ui/src/app.rs
  - manuals/cli/queue.md
  - manuals/mcp.md
related_skills: []
followups: []
tags: [approval, queue, mcp, surface-parity]
---

# Task: agent edit queued approval

## Request
"Currently, we cannot edit a queued approval. But sometimes I tell the agent to
edit some queued-to-approval action. We want agent to be able to edit approval."

## Context loaded
- AGENTS.md task lifecycle + .agent/context/conventions.md (surface parity,
  invariant 2: agent never approves/rejects).
- Approval gate: crates/warren-core/src/approval.rs.
