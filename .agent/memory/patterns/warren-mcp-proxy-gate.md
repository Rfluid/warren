---
id: warren-mcp-proxy-gate
type: pattern
title: Sensors/actuators are upstream MCP servers fronted by a warren proxy gate
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
discovered: 2026-06-18
source_task: 2026-06-19-001-mcp-oriented-sensor-architecture-warren-proxy-gate-workspace-doctor-design-docs
source_refs:
  - path: docs/engineering/mcp-proxy.md
  - path: crates/warren-core/src/approval.rs
  - path: crates/warren-mcp/src/tools.rs
owner: "@rfluid"
confidence: high
tags: [architecture, mcp, sensors, approval, design]
supersedes: ~
---

# Sensors/actuators are upstream MCP servers fronted by a warren proxy gate

## What
The agent talks to **only** `warren-mcp`. In `proxy <server>` mode it fronts an upstream
comms MCP (WhatsApp/Discord/Jira). Read tools pass through within a warren-enforced
scope; act tools (a server's `WrapPolicy.approval_tools`) become `ApprovalRequest`s
(`actuator = "mcp:<server>.<tool>"`) instead of forwarding. On human approve,
**warren-core re-spawns the upstream MCP** and makes the real call with the edited
payload. A "sensor" = a server whose tools are all reads; the `SensorKind` enum +
in-process `Sensor` trait are deprecated. Resolves open-question Q3.

## Why it matters
Keeps warren — not the upstream MCP — the source of truth for scope + the human gate,
for ANY MCP tool, while reusing the ecosystem instead of hand-writing adapters. The gate
(`approval.rs`) is reused verbatim, so the two-class invariant (outward never Auto) and
"agent can't `queue_approve`/`queue_reject`" still hold. A direct, un-proxied upstream
entry in `.mcp.json` silently bypasses scope + gate — that's conventions invariant 6 and
a doctor check.

## How to apply
Adding comms? Register an `McpServer` + `WrapPolicy` (don't write an adapter). Classify
outward tools fail-closed (unknown = gated). Execute approved `mcp:*` calls in
`actuators::execute` via a core MCP client that re-spawns the upstream (assumes
reconnect-safe; session lives in the bridge/compose). See [[destructive-op-mcp-parity]]
for why `doctor_fix` etc. still belong on MCP, and [[doctor-extensibility]].
