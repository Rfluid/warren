---
title: Warren — open questions
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
source_refs:
  - path: docs/product/user-flows.md
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [docs, open-questions]
---

# Open questions

Resolve before or during the step that depends on them.

## Resolved (2026-06-17, via user-flows refinement)

- **D1 — durable store + sync.** SQLite is the durable store, **git-synced as
  text** (serialize tables to diffable files, rebuild `.db` on pull). Chosen
  over committing the binary `.db` to keep merges clean. → `docs/data-model.md`.
- **D2 — sync cadence.** Auto-commit on milestones + 10s-idle debounce;
  auto-push after commit (~30s debounce); auto-pull on start/focus/60s poll. All
  default-on, toggleable, plus manual buttons.
- **D3 — pull conflicts.** Auto-pull halts on conflict and surfaces the path;
  human resolves in editor/agent. No last-write-wins.
- **Q6 — approval granularity.** Resolved into the **two-class trust model**:
  outward comms always `RequireHuman`; internal work `Auto` by default, toggled
  per task. → `docs/user-flows.md`, `docs/architecture.md`.

- **Q1 (Step 0, blocking): multi-subscription auth.** How to run distinct Claude
  subscriptions per workspace on one machine? Likely isolated config/credential
  dirs per workspace, with the runner pointing each agent at the right one.
  Needs a real spike — don't assume.
- **Q2 (Step 2): how does warren-core invoke Claude?** Claude Code headless CLI
  vs Agent SDK. Which gives clean per-invocation credential + MCP-tool scoping?
- **Q3 — RESOLVED (2026-06-18): MCP transport for sensors/actuators.** Sensors and
  actuators are **upstream MCP servers fronted by a warren proxy** (`warren-mcp proxy
  <server>`). The agent talks only to warren; read tools pass through within scope, act
  tools become `ApprovalRequest`s, and core re-spawns the upstream MCP to execute on
  approve. The `SensorKind` enum + in-process `Sensor` trait are deprecated.
  → `docs/engineering/mcp-proxy.md`, `docs/engineering/doctor.md`.

  Follow-on sub-questions opened by this resolution:
  - **Q3a — scope enforcement shape.** How does the proxy enforce `WrapPolicy.scope`?
    Per-tool argument rewriting (clamp/reject ids) vs filtering the tool list vs both.
    Likely per-MCP. Deferred — the user will tackle fine-grained scope as a later option.
  - **Q3b — tool classification for non-recommended MCPs.** Warren ships defaults for
    recommended MCPs; for others the human sets `approval_tools`. How to make that safe
    by default (fail-closed: unknown tool treated as gated until classified)?
  - **Q3c — rejected-approval retention.** Recommend: keep rejected requests as stale
    records (audit/diff) rather than delete; `feedback` rides back to the agent. Confirm.
  - **Q3d — re-spawn vs stateful upstream.** Re-spawn-on-approve assumes the upstream is
    reconnect-safe. A doctor check flags servers that aren't; daemon-mode is the fallback.
- **Q4 (Step 6): WhatsApp unofficial bridge choice.** Which compose
  (e.g. whatsmeow-based)? ToS/risk acceptable for personal use only.
- **Q5 (Step 5): GPUI local API transport.** In-process (UI links core) vs a
  loopback socket (UI + CLI both clients). Affects whether core is a library or
  a daemon. Note: the location-agnostic boundary (cloud-split) leans toward a
  socket/API, not in-process linking.
