---
title: "UI: the text dashboard"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-ui/src/text_dashboard.rs
  - path: justfile
owner: "@rfluid"
tags: [manuals, ui, fallback]
---

# Text dashboard (no-GPU fallback)

When you can't run the GPUI desktop app — a headless server, an SSH session, CI,
or any box without a display/font stack — `warren-ui` has a text-only build that
talks to the **same** `warren-core` engine.

## Launch

```bash
just ui-text
# = cargo run -p warren-ui --no-default-features
```

## What it shows

A read-only snapshot of every workspace and, per workspace:

- **Approval queue** — pending requests (id, actuator, draft).
- **Tasks** — id, state, title.
- **Schedules** — id, name, spec, enabled.

If there are no workspaces it tells you how to add one:
`warren workspace add <id> <path> [--agent <id>]`.

## When to use which

| | Desktop ([desktop.md](desktop.md)) | Text dashboard |
|---|---|---|
| Interactivity | Full (approve, edit, toggle, tick) | Read-only view |
| Requirements | GPU / display / fonts | None |
| Build | default features | `--no-default-features` |

The text dashboard is for **seeing** state. To **act** on a headless box, use
the CLI (`warren queue approve`, `warren task state`, `warren tick`, …) — it has
the full surface. See the [CLI reference](../README.md#cli-reference-per-command-group).
