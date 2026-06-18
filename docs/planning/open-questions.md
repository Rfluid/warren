---
title: Warren — open questions
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: docs/product/user-flows.md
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
- **Q3 (Step 3+): MCP transport for sensors/actuators.** Are they in-process
  modules or separate MCP servers the agent connects to? Separate servers make
  the "agent can only call permitted tools" boundary cleaner.
- **Q4 (Step 6): WhatsApp unofficial bridge choice.** Which compose
  (e.g. whatsmeow-based)? ToS/risk acceptable for personal use only.
- **Q5 (Step 5): GPUI local API transport.** In-process (UI links core) vs a
  loopback socket (UI + CLI both clients). Affects whether core is a library or
  a daemon. Note: the location-agnostic boundary (cloud-split) leans toward a
  socket/API, not in-process linking.
