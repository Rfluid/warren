---
title: Warren — architecture
status: current
version: 0.1.1
last_updated: 2026-07-03
last_verified: 2026-07-03
source_refs:
    - path: Cargo.toml
    - path: crates/warren-types/src/lib.rs
    - path: crates/warren-core/src/lib.rs
    - path: crates/warren-mcp/src/main.rs
    - path: docs/engineering/mcp-proxy.md
    - path: docs/engineering/doctor.md
    - path: docs/product/user-flows.md
    - path: .agent/context/conventions.md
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
3. **Brain** — Claude agents that read sensor output and _propose_ actuator calls.

Because sensors hold no act capability, a hallucinating or compromised brain
still cannot send anything that hasn't passed the human gate.

### How sensors + actuators are implemented: the MCP proxy gate

Sensors and actuators are **not** hand-written adapters. They are real upstream MCP
servers (WhatsApp/Discord/Jira MCPs from the ecosystem) reached **through a warren
proxy** — warren is the only MCP the agent talks to. The proxy passes read/observe
tools through (a **sensor** = a server whose tools are all reads) and converts act
tools into `ApprovalRequest`s (**actuator** = a server's gated `approval_tools`). This
keeps warren the source of truth for **scope** and the **gate** for any MCP tool, and
deprecates the old `SensorKind` enum + in-process `Sensor` trait. Full design:
[`mcp-proxy.md`](mcp-proxy.md). (Resolves open-question Q3.)

## Component map

```
┌──────────────────────────────────────────────┐
│ warren-core (Rust)                            │
│  registry   — workspaces + MCP servers + creds │
│  scheduler  — cron-like, per workspace         │
│  approval   — human-in-loop gate (SAFETY CORE) │
│  actuators  — execute on approve (incl. mcp:*) │
│  mcp-client — re-spawn upstream MCP on approve  │
│  doctor     — workspace health + fixes          │
│  runner     — spawns Claude agent per task      │
│  docker     — up/down/restart side composes     │
│  api        — local loopback API                │
└───────┬───────────────────────────────────────┘
        │
   ┌────▼─────────────────────────────────────┐
   │ warren-mcp (the agent's ONLY MCP)         │
   │  • warren tools (read/manage/propose)     │
   │  • proxy <server> → upstream comms MCP    │
   └────┬───────────────────────┬──────────────┘
   reads pass through      act tools → ApprovalRequest (gate)
        │                        │ (on approve, core re-spawns upstream)
   ┌────▼──────────┐       ┌─────▼───────────────┐
   │ upstream MCPs │       │ docker composes      │
   │ WhatsApp/     │◄──────│ (WhatsApp bridge, …) │
   │ Discord/Jira  │       │ core supervises      │
   └───────────────┘       └──────────────────────┘

  warren-ui (GPUI)  ──── local API ────  warren-core
  warren-cli        ──── local API ────  warren-core
  warren-mcp        ──── local API ────  warren-core   (the agent's surface)
```

The **agent** reaches warren — and _only_ warren — through `warren-mcp`, a
per-workspace MCP server (stdio JSON-RPC) wired by each workspace's `.mcp.json`. It
exposes warren's own tools (reads + task/schedule management + actuator _propose_) and,
in `proxy <server>` mode, fronts each upstream comms MCP. It deliberately has **no
approve/reject**: an agent that could approve its own outward send would collapse the
gate. So the brain proposes (or calls a wrapped tool, which _becomes_ a proposal); the
human (via UI/CLI) is the only one who can approve. See [`mcp-proxy.md`](mcp-proxy.md).

## Crates (Cargo workspace)

| Crate          | Role                                                                                                                                                                                                                                      |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `warren-types` | Shared domain types: `Workspace`, `SensorBinding`, `ApprovalPolicy`, `ApprovalRequest`, `Task`.                                                                                                                                           |
| `warren-core`  | Orchestration engine. Modules: `registry`, `scheduler`, `approval`, `runner`, `docker`, `api`.                                                                                                                                            |
| `warren-cli`   | `warren` binary. Drives the core. Argument parsing via **clap** (derive). Full parity with the UI (workspaces, agents, sensors, tasks, queue, schedules, sync, docker, run/tick); list commands paginate (`--limit`/`--offset`).          |
| `warren-mcp`   | `warren-mcp` binary. Per-workspace MCP server (stdio JSON-RPC) — the agent's tool surface **and** the proxy (`proxy <server>`) fronting upstream comms MCPs. Reads + task/schedule management + actuator _propose_; never approve/reject. |
| `warren-ui`    | Desktop app built with **GPUI** (Zed's UI framework). Reads/writes core via the local API.                                                                                                                                                |

`warren-core` modules: `registry` (+ `McpServer` config), `store` (SQLite + text export),
`approval`, `actuators` (incl. the `mcp:*` branch), `mcp_client` (re-spawns an upstream
MCP to execute an approved `mcp:*` call), `doctor`, `scheduler`, `runner`, `docker`,
`sync`, and the `engine` façade (the API boundary). The old in-process `sensors` module +
`Sensor` trait are **deprecated** in favor of wrapped upstream MCP servers
([`mcp-proxy.md`](mcp-proxy.md)); the gate is unchanged because a wrapped act tool reuses
`approval` verbatim.

Each of `engine`, `store`, `registry`, `doctor`, `runner`, `integration` (and the
equivalent hot spots in `warren-ui` and `warren-cli`) is a module **directory**, not a
single file — `foo.rs` declares submodules under `foo/`, grouped by concern, so no file
grows past a few hundred lines. See the code-organization rule in
[`.agent/context/conventions.md`](../../.agent/context/conventions.md).

## Key design decisions

- **Workspace = isolation boundary.** Own config, own permitted sensors, own
  approval policy, own git remotes, **own Claude credential/subscription**.
  Permission to observe a conversation = binding it to a workspace.
- **Approval as a first-class object.** Every actuator call the brain wants
  becomes an `ApprovalRequest`. `ApprovalPolicy` decides Auto / RequireHuman /
  Forbid. Trust is **two-class**, not one global default:
    - _Outward comms_ (`whatsapp.send`, `discord.send`, …) → always
      `RequireHuman`. The brain composes a **draft**, the human edits the exact
      text, approves, then the actuator sends on the wire. Cannot be relaxed to
      silent send (safety invariant).
    - _Internal work_ (`git.commit`, `task.update`, `memory.write`, …) → `Auto`
      by default, toggled to `RequireHuman` per task.
- **Sensors are wrapped MCP servers (pull).** A scheduled tick runs the agent; the
  agent pulls new messages via the proxied upstream MCP's read tools (the MCP's own
  pagination + an optional proxy "since-cursor" default), then writes/updates `Task`s
  and/or proposes `ApprovalRequest`s (drafts). No warren-side adapter or enum.
- **Doctor keeps a workspace well-formed.** As setup grows (proxy entries, wrapped
  servers, credentials), `doctor` checks the workspace and offers deterministic fixes
  or a copyable agent prompt. Every setup change adds a check ([`doctor.md`](doctor.md)).
- **Docker supervision.** Core owns lifecycle of bridge-integration composes and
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
