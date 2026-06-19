---
task_id: 2026-06-19-001-mcp-oriented-sensor-architecture-warren-proxy-gate-workspace-doctor-design-docs
---

# Steps

1. Read current state: `sensors.rs` (trait+cursor, no adapter, no notify), `approval.rs`
   (gate, two-class, `is_outward`), `tools.rs` (MCP surface), `registry.rs:340` (.mcp.json),
   roadmap/open-questions (Q3 open). Confirmed sensors don't push to the agent today.
2. Plan mode. 3 forks settled with user: docs-only scope; sensors→wrapped MCP servers
   (deprecate SensorKind); approve-exec = core re-spawns upstream MCP.
3. Wrote design docs (mcp-proxy.md, doctor.md), then reconciled architecture/data-model/
   user-flows/vision/roadmap/open-questions + manuals + .agent. Locked naming:
   `McpServer`/`WrapPolicy`/`mcp:<server>.<tool>`.
4. Verify: doc-staleness → 0 missing (drift lines = pre-existing sha recommendations +
   new untracked files). All new cross-links resolve.
