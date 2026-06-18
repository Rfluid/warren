---
title: "UI: the desktop app"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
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
│ Workspaces │  [ Approvals | Tasks | Schedules |         │
│  • work    │    Sensors | Sync & Health ]               │
│  • personal│                                            │
│  + add…    │   (selected pane content)                  │
├────────────┴───────────────────────────────────────────┤
│  status bar                                             │
└─────────────────────────────────────────────────────────┘
```

- **Workspace switcher (sidebar)** — pick the active workspace; switching
  switches everything. An **add form** registers a new workspace inline (same as
  `warren workspace add`).
- **Tabbed main area** — five panes (below).
- **Status bar** — at-a-glance state.

## The five panes

| Pane | What you do |
|---|---|
| **Approvals** | The gate. See each pending request, **edit the draft** inline, **approve** (fires / sends on the wire) or **reject**. Outward sends always appear here. |
| **Tasks** | Browse tasks; set **state**; toggle **trust** (auto ↔ checkpoint). Includes an **agent box** to run an ad-hoc prompt in the workspace (flow F6). |
| **Schedules** | Add / remove schedules and **tick** the workspace to fire due ones. |
| **Sensors** | View bound sensors (what the workspace observes). |
| **Sync & Health** | Git sync (commit / push / pull / status) and docker compose health (up / down / restart / status). |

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
