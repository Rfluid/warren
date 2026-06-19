---
task_id: 2026-06-19-001-mcp-oriented-sensor-architecture-warren-proxy-gate-workspace-doctor-design-docs
result: done
ended: 2026-06-18
---

# Outcome

## Result
Done — design + docs AND the implementation (user later said "implement everything,
YOLO"). MCP proxy gate + wrapped-server registry + workspace doctor are shipped across
all four crates (commit f730209 on branch `feat/mcp-proxy-doctor`); docs reconciled to
"implemented". Resolves Q3. Roadmap Steps 7–9 ✅. See steps.md for the build log + the
end-to-end verification (fake upstream MCP).

## What shipped
- NEW `docs/engineering/mcp-proxy.md`, `docs/engineering/doctor.md` (design specs).
- Rewrote `docs/engineering/architecture.md` (component map + sensor/actuator section),
  `docs/engineering/data-model.md` (McpServer/WrapPolicy, `mcp:<server>.<tool>` actuator,
  `feedback`; deprecated SensorKind/Binding/Cursor).
- `docs/product/user-flows.md` (F2 rewrite + F11 MCP-approval + F12 doctor),
  `vision.md`; `docs/planning/{roadmap.md (Steps 7–9), open-questions.md (Q3 resolved + Q3a–d)}`,
  `docs/README.md`.
- NEW manuals `mcp-servers.md`, `doctor.md`, `cli/doctor.md`, `cli/mcp-servers.md`;
  updated `mcp.md` (proxy mode + doctor tools), `ui/desktop.md` (Doctor + MCP panes),
  `cli/sensor.md` (superseded), `concepts.md`, `README.md`.
- `.agent`: conventions invariants 6 (comms only via proxy) + 7 (setup change ⇒ doctor
  check); 3 memory patterns (`warren-mcp-proxy-gate`, `doctor-extensibility`,
  `zed-style-copy-block`) + INDEX; AGENTS.md read-first pointers.

## What was learned
- Q3 resolved: warren is the agent's ONLY MCP; it proxies upstream comms MCPs, reusing
  the existing `approval.rs` gate verbatim (act tool → `mcp:<server>.<tool>` approval).
- The two-class gate generalizes cleanly to arbitrary MCP tools — no parallel mechanism.

## Follow-ups (roadmap Steps 7–9, code)
- McpServer/WrapPolicy registry + `.mcp.json` proxy emission; `warren-mcp proxy <id>`.
- core MCP client + `actuators::execute` `mcp:*` branch (re-spawn on approve); `feedback`.
- doctor engine/CLI/MCP/UI + `code_block_with_copy` helper.
- Open: Q3a (scope enforcement shape), Q3b (fail-closed classification), Q3d (re-spawn vs
  stateful upstream).
