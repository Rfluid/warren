---
title: Warren — architecture
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: Cargo.toml
  - path: crates/warren-types/src/lib.rs
  - path: crates/warren-core/src/lib.rs
  - path: crates/warren-mcp/src/main.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [docs, architecture]
---

# Warren — architecture

## The core separation

Three concerns, kept deliberately apart. Mushing them together is the usual
mistake; keeping them split is what makes the safety guarantees hold.

1. **Sensors** — observe comms (WhatsApp / Discord / Jira). **Pull-only. Never act.**
2. **Actuators** — perform side effects (git commit, send message, restart compose).
   **Every call is gated by the approval queue.**
3. **Brain** — Claude agents that read sensor output and *propose* actuator calls.

Because sensors hold no act capability, a hallucinating or compromised brain
still cannot send anything that hasn't passed the human gate.

## Component map

```
┌─────────────────────────────────────────────┐
│ warren-core (Rust)                           │
│  registry   — workspaces + credential resolve│
│  scheduler  — cron-like, per workspace        │
│  approval   — human-in-loop gate (SAFETY CORE)│
│  runner     — spawns Claude agent per task    │
│  docker     — up/down/restart side composes   │
│  api        — local loopback API              │
└───────┬──────────────────┬──────────────────┘
        │                  │
   ┌────▼─────┐       ┌─────▼──────┐
   │ sensors  │       │ actuators  │   (MCP servers, workspace-scoped)
   │ (MCP)    │       │ (MCP)      │
   └────┬─────┘       └─────┬──────┘
        │                   │
  WhatsApp/Discord/    git push, send msg,
  Jira adapters        run repo task, restart compose
        │
   ┌────▼──────────────────────────┐
   │ docker composes (WhatsApp      │
   │ bridge, etc.) — core supervises│
   └────────────────────────────────┘

  warren-ui (GPUI)  ──── local API ────  warren-core
  warren-cli        ──── local API ────  warren-core
  warren-mcp        ──── local API ────  warren-core   (the agent's surface)
```

The **agent** reaches warren through `warren-mcp` — a per-workspace MCP server
(stdio JSON-RPC) wired by each workspace's `.mcp.json`. It exposes reads + task/
schedule management + actuator *propose*, but deliberately **no approve/reject**:
an agent that could approve its own outward send would collapse the gate. So the
brain proposes; the human (via UI/CLI) is the only one who can approve.

## Crates (Cargo workspace)

| Crate | Role |
|---|---|
| `warren-types` | Shared domain types: `Workspace`, `SensorBinding`, `ApprovalPolicy`, `ApprovalRequest`, `Task`. |
| `warren-core` | Orchestration engine. Modules: `registry`, `scheduler`, `approval`, `runner`, `docker`, `api`. |
| `warren-cli` | `warren` binary. Drives the core. Argument parsing via **clap** (derive). Full parity with the UI (workspaces, agents, sensors, tasks, queue, schedules, sync, docker, run/tick); list commands paginate (`--limit`/`--offset`). |
| `warren-mcp` | `warren-mcp` binary. Per-workspace MCP server (stdio JSON-RPC) — the agent's tool surface. Reads + task/schedule management + actuator *propose*; never approve/reject. |
| `warren-ui` | Desktop app built with **GPUI** (Zed's UI framework). Reads/writes core via the local API. |

`warren-core` modules are now real: `registry`, `store` (SQLite + text export),
`approval`, `actuators`, `scheduler`, `runner`, `docker`, `sync`, `sensors`, and
the `engine` façade (the API boundary). Sensors and actuators live as in-process
modules today; they can be split into their own crates / MCP servers later
without changing the gate (the `Sensor` trait already holds no actuator).

## Key design decisions

- **Workspace = isolation boundary.** Own config, own permitted sensors, own
  approval policy, own git remotes, **own Claude credential/subscription**.
  Permission to observe a conversation = binding it to a workspace.
- **Approval as a first-class object.** Every actuator call the brain wants
  becomes an `ApprovalRequest`. `ApprovalPolicy` decides Auto / RequireHuman /
  Forbid. Trust is **two-class**, not one global default:
  - *Outward comms* (`whatsapp.send`, `discord.send`, …) → always
    `RequireHuman`. The brain composes a **draft**, the human edits the exact
    text, approves, then the actuator sends on the wire. Cannot be relaxed to
    silent send (safety invariant).
  - *Internal work* (`git.commit`, `task.update`, `memory.write`, …) → `Auto`
    by default, toggled to `RequireHuman` per task.
- **Sensors are pull + cursor.** Scheduler tick → sensor fetches new messages
  since last cursor → brain → writes/updates `Task`s and/or emits
  `ApprovalRequest`s (drafts) to the queue.
- **Docker supervision.** Core owns lifecycle of sidecar composes and
  health-checks them, exposing `restart_compose(name)` as an actuator.
- **Git sync engine.** Core auto commits/pushes/pulls each workspace folder to
  its remote; durable SQLite is serialized to text for diffable, mergeable
  history (see `docs/data-model.md`). Conflicts halt auto-pull and surface the
  path for manual resolution.
- **Location-agnostic boundary.** Core talks to surfaces and workers over an API
  boundary (no in-process shortcuts), so tasks, schedules, and sensors can run
  local now and in the cloud later. V1 is all-local.

## UI (GPUI)

Views: workspace switcher; approval queue (approve/reject inline); proposed
tasks & follow-ups; schedule + docker/bridge health. The UI is a thin client —
all state and policy live in `warren-core` behind the local API.

## Multi-subscription note (known sharp edge)

Running distinct Claude subscriptions per workspace on one machine needs
isolated credential/config dirs (one per subscription). The exact mechanics for
the Claude subscription auth must be verified early — see `docs/roadmap.md`
step 0 and `docs/open-questions.md`.
