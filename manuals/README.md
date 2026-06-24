---
title: Warren user manuals
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: justfile
  - path: docs/engineering/mcp-proxy.md
  - path: docs/engineering/feed.md
owner: "@rfluid"
tags: [manuals, index]
---

# Warren manuals

How to **use** Warren — a local-first orchestrator that runs Claude Code agents
against your chosen communications and repos, keeping you in the loop on
anything that acts outward.

These manuals are task- and surface-oriented. For the design rationale (the
*why* and the *what*), see [`docs/`](../docs/README.md).

## Start here

| Manual | What it gives you |
|---|---|
| [getting-started/install.md](getting-started/install.md) | Install the `warren` CLI (source or release) and verify it. |
| [getting-started/quickstart.md](getting-started/quickstart.md) | First workspace → task → gated send → tick, in ~5 minutes. |
| [concepts.md](concepts.md) | The handful of ideas every other manual assumes (workspace, sensor, task, approval, trust). |

## The three surfaces

Every operation is reachable from the human surfaces; pick whichever fits the
moment.

- **CLI** (`warren`) — scriptable, the source of truth for what's possible.
- **Desktop UI** (GPUI) — click-driven panes over the same engine.
- **Agent** — talk to the workspace agent directly (`warren run`). The agent
  acts through warren via the [`warren-mcp`](mcp.md) tool surface — scoped to its
  workspace, able to propose but never approve.

## CLI reference (per command group)

| Manual | Commands |
|---|---|
| [cli/workspace.md](cli/workspace.md) | `warren workspace add\|list\|show\|remove` |
| [cli/agent.md](cli/agent.md) | `warren agent list\|add\|remove\|default` |
| [cli/mcp-servers.md](cli/mcp-servers.md) | `warren mcp add\|wrap\|list\|remove` — register + wrap upstream MCPs (replaces `warren sensor`). |
| [cli/sensor.md](cli/sensor.md) | _superseded_ → see `cli/mcp-servers.md`. Legacy `warren sensor add\|list`. |
| [cli/task.md](cli/task.md) | `warren task add\|list\|show\|state\|trust` |
| [cli/feed.md](cli/feed.md) | `warren feed post\|list\|show\|read\|remove` — read-only agent briefs (digests). |
| [cli/queue.md](cli/queue.md) | `warren queue list\|show\|propose\|approve\|reject` |
| [cli/workflow.md](cli/workflow.md) | `warren workflow add\|list\|update\|run\|remove` |
| [cli/schedule.md](cli/schedule.md) | `warren schedule add\|list\|remove` (each runs a workflow) |
| [cli/doctor.md](cli/doctor.md) | `warren doctor check\|fix` — workspace health + fixes. |
| [cli/sync.md](cli/sync.md) | `warren sync commit\|push\|pull\|status` |
| [cli/docker.md](cli/docker.md) | `warren docker up\|down\|restart\|status` |
| [cli/run-and-tick.md](cli/run-and-tick.md) | `warren run`, `warren tick` |

## Desktop UI

| Manual | What it covers |
|---|---|
| [ui/desktop.md](ui/desktop.md) | The GPUI app: switcher sidebar, tabbed panes, status bar. |
| [ui/text-dashboard.md](ui/text-dashboard.md) | The `--no-default-features` text fallback (no GPU/font stack). |

## Agent surface (MCP)

| Manual | What it covers |
|---|---|
| [mcp.md](mcp.md) | `warren-mcp` — the workspace-scoped tool surface the agent drives (read + manage tasks/schedules + propose; never approve). Bootstrapped via `.mcp.json`. Also the **proxy** fronting upstream comms MCPs. |
| [mcp-servers.md](mcp-servers.md) | Choosing, wrapping, and recommended upstream MCP servers — how a sensor/actuator is now a wrapped MCP. |
| [doctor.md](doctor.md) | Keep a workspace well-formed — checks, deterministic fixes, and the copy-prompt → agent self-heal loop. |

## Task guides (step by step)

| Guide | Goal |
|---|---|
| [guides/onboard-workspace.md](guides/onboard-workspace.md) | Register and scaffold a workspace, pick its agent + remote. |
| [guides/task-lifecycle.md](guides/task-lifecycle.md) | What a task is, create-vs-run, states, and the tackle gap. |
| [guides/bind-sensors.md](guides/bind-sensors.md) | Scope exactly what Warren observes. |
| [guides/approval-workflow.md](guides/approval-workflow.md) | The safety gate: propose → edit draft → approve → wire. |
| [guides/scheduling.md](guides/scheduling.md) | Recurring agent work + how `tick` fires it. |
| [guides/sync.md](guides/sync.md) | Git as the sync transport; commit/push/pull, conflicts. |
| [integrations.md](integrations.md) | Declare, spawn, and health-check service adapters (`integration.toml`); `warren integration …` + the Integrations pane. |
| [guides/docker-bridge.md](guides/docker-bridge.md) | Author a bridge integration end to end (the always-on bridge + stateless shim split). |

## Status note

Warren is mid-build (roadmap Steps 1–4 done, 5–6 partial — see
[`docs/planning/roadmap.md`](../docs/planning/roadmap.md)). Where a surface is a
stub, the manual says so explicitly. **Sensors are now wrapped upstream MCP servers**
fronted by a warren proxy (Steps 7–8, shipped:
[`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md)); the legacy
enum-based `warren sensor` still works alongside during migration. **Doctor** (Step 9) is
shipped across CLI/UI/MCP. Outward sends to the built-in `*.send` actuators still land in
a local git-tracked `state/outbox.jsonl` ("the wire"); a wrapped MCP send goes to the
real upstream on approve. Recommended-MCP pins in
[`mcp-servers.md`](mcp-servers.md) are still TBD.
