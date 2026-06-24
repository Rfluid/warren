---
title: Warren docs index
status: current
version: 0.1.0
last_updated: 2026-06-23
last_verified: 2026-06-23
source_refs: []
owner: "@rfluid"
tags: [docs, index]
---

# Warren docs

Design and decision records for Warren — the **why** and the **what**. For the
**how to use it**, see the [user manuals](../manuals/README.md).

## Product

What Warren is and how a human uses it.

| Doc | What it covers |
|---|---|
| [product/vision.md](product/vision.md) | What Warren is, goals, hard constraints, stack, scope. |
| [product/user-flows.md](product/user-flows.md) | What the human does end to end; trust model, core objects, the 10 flows (F1–F10). |

## Engineering

How Warren is built.

| Doc | What it covers |
|---|---|
| [engineering/architecture.md](engineering/architecture.md) | Sensor/actuator/brain split, component map, crates, design decisions. |
| [engineering/mcp-proxy.md](engineering/mcp-proxy.md) | Sensors/actuators as upstream MCP servers fronted by a warren proxy gate; `McpServer`/`WrapPolicy`; approval-on-tool-call. |
| [engineering/integrations.md](engineering/integrations.md) | What an integration is (role/goal); the `integration.toml` contract; lifecycle verbs warren spawns; two-layer health (container + readiness). |
| [engineering/doctor.md](engineering/doctor.md) | Workspace health checks + deterministic/agent-prompt fixes across CLI/UI/MCP; the extensibility contract. |
| [engineering/data-model.md](engineering/data-model.md) | SQLite durable + git-synced-as-text, core types, secrets handling. |
| [engineering/ui-selectable-text.md](engineering/ui-selectable-text.md) | Read-only drag-selectable/copyable text in GPUI without a `TextInput`; the `SelectableText` element + the funnel rule (grep-enforced). |

## Planning

Where the build is and what is still undecided.

| Doc | What it covers |
|---|---|
| [planning/roadmap.md](planning/roadmap.md) | Ordered build steps; current status. |
| [planning/open-questions.md](planning/open-questions.md) | Unresolved decisions, tagged by the step that needs them. |

## User manuals

Task- and surface-oriented how-to guides live under [`manuals/`](../manuals/README.md):
install, quickstart, the `warren` CLI reference per command group, the desktop
UI, and step-by-step guides (onboarding a workspace, binding sensors, the
approval workflow, scheduling, sync, the docker bridge).

For the agent working contract (task lifecycle, memory, audit), see the repo
root [`AGENTS.md`](../AGENTS.md) and `.agent/context/`.
