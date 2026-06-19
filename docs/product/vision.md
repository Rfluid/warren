---
title: Warren — vision & scope
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
source_refs:
  - path: docs/product/user-flows.md
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [docs, vision]
---

# Warren — vision

**One line:** a local-first orchestrator that puts Claude Code agents everywhere
communication and work happen, with the human kept in the loop on anything that
acts outward.

## Goals

- Agents periodically **observe** chosen comms (WhatsApp, Discord, Jira) and
  **propose** tasks and follow-ups the human approves manually.
- Agents run **scheduled work** inside chosen repos.
- A **GPUI desktop UI** surfaces everything: proposed tasks, the approval queue,
  schedules, and bridge/docker health.

## Hard constraints (these shape the design)

1. **Permission-scoped observation.** An agent sees only conversations bound to
   its workspace. Permission is a workspace binding, not a global grant.
2. **Two-class trust.** *Outward comms* (e.g. "reply to my boss on WhatsApp")
   **always require human approval**: warren drafts, the human edits the exact
   text, approves, then warren sends it on the wire. *Internal work* (repo /
   file / task-list / memory) runs **auto by default**, toggled to
   require-approval per task. Outward send can never be relaxed to silent send.
   See `docs/user-flows.md`.
3. **Several workspaces.** Split work / personal / projects. Each is isolated:
   own config, own permitted sensors, own approval policy, **own Claude
   subscription**, own git remote.
4. **Git is the sync transport.** Each workspace is a folder + git remote.
   Durable state (task list, approvals, schedules, config) lives in SQLite and
   is committed **as text** so it diffs, merges, and syncs across devices; the
   `.db` is rebuilt locally on pull. Auto commit/push/pull are default-on
   (toggleable) with manual buttons. The only ephemeral piece is the memory
   recall index.
5. **Runs locally.** External service APIs / MCPs are allowed, but the
   orchestrator runs on the user's machine. Comms are reached through **real MCP
   servers fronted by a warren proxy** that enforces scope + the gate — warren stays
   the source of truth, not the upstream MCP. See `docs/engineering/mcp-proxy.md`.
6. **Docker-composed integrations.** Unofficial APIs (e.g. WhatsApp bridge) run
   as docker composes the agent can kill and relaunch.
7. **Agent-agnostic workspace.** Each workspace carries `.agent/` plus
   `AGENT.md` / `AGENTS.md` / `CLAUDE.md` entrypoints (same shape as this repo).
   Not tied to one agent vendor.
8. **Local-first, cloud-ready.** V1 runs entirely local, but a hard API
   boundary between core and every surface/worker keeps tasks, schedules, and
   sensors **location-agnostic** so some can later run in the cloud.

## Stack

- **Rust** orchestrates everything (`warren-core`).
- **GPUI** (Zed's Rust GPU UI) for the desktop UI (`warren-ui`).
- **Claude subscription** drives the agents; different workspaces can use
  different subscriptions.
- **Docker Compose** for sidecar integrations, supervised by the core.

## Name

**Warren** — a network of connected burrows. Each workspace is a burrow;
the orchestrator is the warren that connects them.

## Explicitly out of scope (for now)

- Multi-user / remote hosting. Single user, local machine.
- Silent outward send. Outward comms always pass the human edit+approve gate.
