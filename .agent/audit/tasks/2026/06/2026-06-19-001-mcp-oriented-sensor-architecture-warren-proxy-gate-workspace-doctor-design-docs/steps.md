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

## Implementation (2026-06-19, same feature — user said "implement everything, YOLO")

Branch `feat/mcp-proxy-doctor`. Built in compiling increments: types → core → cli → mcp →
ui. Commit f730209.

- types: McpServer/WrapPolicy/ReadTools, Workspace.mcp_servers, ApprovalRequest.feedback,
  is_outward("mcp:*")=true, doctor types.
- core: registry MCP CRUD + .mcp.json regen; mcp_client (stdio JSON-RPC, re-spawn);
  actuators mcp:* branch (apply edited draft); approval threads servers + reject feedback;
  doctor module; store feedback column + migration.
- mcp: `proxy <server>` mode (reads pass through, gated→approval, never forwards act);
  doctor_check/doctor_fix tools.
- cli: `warren mcp add|wrap|list|remove`, `warren doctor check|fix`, `queue reject
  --feedback`. clap `allow_hyphen_values` on --arg.
- ui: MCP servers pane + Doctor tab + reusable copy_block.

Decision during build: proxy re-spawns the upstream per call (no persistent daemon) —
matches the re-spawn-on-approve assumption, far simpler/robust. Kept legacy SensorKind
intact (additive).

End-to-end verified with a python fake upstream MCP: tools/list passthrough; read tool
forwarded; gated `send_message` → pending approval; approve re-spawned upstream and sent
the **edited draft**; reject --feedback surfaced to agent; doctor catches missing-on-PATH
(agent prompt) + fixes entrypoints/gitignore deterministically. clippy clean, 12 tests
pass, doc-staleness 0 missing.
