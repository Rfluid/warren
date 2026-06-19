---
task_id: 2026-06-19-001-mcp-oriented-sensor-architecture-warren-proxy-gate-workspace-doctor-design-docs
last_updated: 2026-06-19T02:45:16Z
---

# Plan

Design-only task. Full approved plan: `~/.claude/plans/abundant-weaving-hamming.md`.

## Approach
Re-architect sensors/actuators around an **MCP proxy gate**: warren sits between the
agent and upstream comms MCPs, enforcing scope + the approval gate. Sensors become
**wrapped MCP servers** (`SensorKind` enum deprecated). Add a **workspace doctor** across
CLI/UI/MCP. Resolves open-question Q3.

Locked decisions: sensors → generic wrapped MCP servers; approval-on-tool-call executes by
core re-spawning the upstream MCP on approve; this task = docs only (Rust is follow-up).

Deliverables: docs/engineering (NEW mcp-proxy.md, doctor.md; rewrite architecture.md,
data-model.md); docs/product (user-flows F2 + new flows, vision); docs/planning (roadmap,
open-questions); manuals (NEW mcp-servers.md, doctor.md, cli/doctor.md, cli/mcp-servers.md;
update mcp.md, ui/desktop.md, cli/sensor.md, concepts.md, README.md); .agent (conventions
invariants 6+7; 3 memory patterns + INDEX; AGENTS.md).

## Success criteria
- doc-staleness clean; frontmatter `last_verified: 2026-06-18`; internal links resolve.
- One consistent `McpServer`/`WrapPolicy` shape + `mcp:<server>.<tool>` actuator naming
  across architecture/mcp-proxy/data-model/manuals.
- Conventions invariants 6+7 reflected in memory patterns + INDEX.

## Risks
- Docs drift from future code: mark engineering docs as *design (not-yet-implemented)*.
- Naming churn: lock `McpServer`/`WrapPolicy`/`mcp:<server>.<tool>` now so code follows docs.
