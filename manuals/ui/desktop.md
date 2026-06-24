---
title: "UI: the desktop app"
status: current
version: 0.3.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-ui/src/app/state.rs
owner: "@rfluid"
tags: [manuals, ui, gpui]
---

# Desktop UI (GPUI)

The desktop app is a **thin client** over the same `warren-core` engine the CLI
uses — every pane just reads engine state and calls the same actions. Built with
GPUI (Zed's Rust UI framework).

## Launch

```bash
warren-ui            # if installed
# or, from a clone:
just ui              # GPUI desktop
just ui-text         # text fallback (see text-dashboard.md)
```

It opens against the default warren home (`$WARREN_HOME` or `~/.warren`). If the
engine can't open, you get a clean error instead of a window-thread panic.

## Layout

```
┌────────────┬───────────────────────────────────────────┐
│ Workspaces │  [ Approvals | Tasks | Workflows |         │
│  • work    │    Schedules | MCP servers | Doctor |      │
│  • personal│    Sync & Health ]                         │
│  + add…    │   (selected pane content)                  │
├────────────┴───────────────────────────────────────────┤
│  status bar                                             │
└─────────────────────────────────────────────────────────┘
```

- **Workspace switcher (sidebar)** — pick the active workspace; switching
  switches everything. An **add form** registers a new workspace inline (same as
  `warren workspace add`).
- **Tabbed main area** — the panes (below).
- **Status bar** — at-a-glance state.

## The panes

| Pane | What you do |
|---|---|
| **Approvals** | The gate. See each pending request, **edit the draft** inline, **approve** (fires / sends on the wire) or **reject**. Outward sends — including wrapped-MCP act tools (`mcp:<server>.<tool>`) — always appear here. |
| **Tasks** | Browse tasks; set **state**; toggle **trust** (auto ↔ checkpoint); **delete** a task (red button, irreversible). Includes a collapsible **Talk to warren** box (reveal folder + copy interactive launch command, flow F6). |
| **Workflows** | Create / edit / delete **workflows** (named, reusable agent prompts) and **run** one on demand. Schedules reference these. |
| **Schedules** | Add / remove schedules (each runs a workflow), pause/resume, **run now**, and **tick** the workspace to fire due ones. |
| **MCP servers** | Register an upstream comms MCP (id + command + comma-separated gated tools), **remove** one; warren proxies it so reads observe within scope and act tools gate. Full args/env via the CLI. See [`../mcp-servers.md`](../mcp-servers.md). |
| **Integrations** | Declared adapters over external services (`integrations/<id>/integration.toml`). **Spawn / stop / restart** and two-layer **health** (container liveness + readiness) per integration; a `bridge` supervises a docker compose, a `direct` one is a per-call MCP. See [`../integrations.md`](../integrations.md). |
| **Doctor** | **Run doctor**; one row per workspace check with a **Fix** button for deterministic problems and a **copyable agent prompt** (Zed-style select+copy) for the rest. See [`../doctor.md`](../doctor.md). |
| **Sensors** | Legacy read-only view of enum-based sensor bindings (superseded by MCP servers). |
| **Sync & Health** | Git sync (commit / push / pull / status). |

Everything here maps 1:1 to a CLI command group — see the
[CLI reference](../README.md#cli-reference-per-command-group) for the exact
semantics of each action.

## Notes

- The UI carries the two-class trust invariant: outward sends are always gated
  in the Approvals pane and cannot be made silent.
- It's a published-crate GPUI build (`gpui` from crates.io), no Zed monorepo
  checkout required.
- No display / font stack (headless box, SSH, CI)? Use the text dashboard:
  [text-dashboard.md](text-dashboard.md).
