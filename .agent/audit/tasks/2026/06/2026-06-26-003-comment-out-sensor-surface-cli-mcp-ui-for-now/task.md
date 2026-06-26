---
id: 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now
title: comment out sensor surface (CLI/MCP/UI) for now
status: done
agent: claude-opus-4-8
started: 2026-06-26T21:43:24Z
ended: 2026-06-26T21:55:00Z
inputs: []
outputs:
  - commit: f743d18
  - crates/warren-cli/src/main.rs
  - crates/warren-mcp/src/tools.rs
  - crates/warren-ui/src/app/state.rs
related_skills: []
followups:
  - re-enable or remove the sensor surface alongside roadmap Step 7
tags: [sensors, cli, mcp, ui, deprecation]
---

# Task: comment out sensor surface (CLI/MCP/UI) for now

## Request
"Let's comment the warren support for sensors for now and add this as a followup."
Scope agreed with user: **surface-only, literal `//` comment-out** (not a feature
gate, not the core types) + open this audit task as the follow-up record.

## Context loaded
- AGENTS.md task lifecycle + doc discipline
- Mapped 87 sensor touchpoints across 5 crates (see steps.md)
- Sensors are already deprecated in favor of wrapped MCP servers (Q3 resolved;
  `warren mcp`). Removal is roadmap Step 7.
