---
title: "CLI: warren sensor"
status: superseded
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/sensors.rs
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [manuals, cli, sensor, superseded]
---

# `warren sensor`

> **Superseded by [`warren mcp`](mcp-servers.md).** A sensor is now a **wrapped MCP
> server** — you register a real upstream comms MCP and warren fronts it through a proxy
> that enforces scope + the gate (resolves open-question Q3 →
> [`docs/engineering/mcp-proxy.md`](../../docs/engineering/mcp-proxy.md)). The
> `SensorKind` enum (`discord`/`whatsapp`/`jira`) is being removed. This page documents
> the current/legacy `warren sensor` shape until the migration lands (roadmap Step 7).

Bind / list sensors — what the workspace **observes** (flow F2). Sensors are
pull-only and scoped: they read only the channels/chats you bind, never anything
else, and they can never act.

## `sensor add <workspace> <kind> <scope_key>`

```bash
warren sensor add work discord 123456789012345678     # a Discord channel id
warren sensor add work whatsapp 55119999999@s.whatsapp.net
warren sensor add work jira "project = OPS AND status = Open"
```

| Arg | Meaning |
|---|---|
| `<workspace>` | Workspace id to bind to. |
| `<kind>` | `discord` \| `whatsapp` \| `jira`. |
| `<scope_key>` | What to watch: channel id, chat JID, or JQL. |

The scope key is exactly the slice Warren may read. Binding a Discord channel
does **not** grant any other channel.

## `sensor list <workspace>`

```bash
warren sensor list work
# discord    {"scope_key":"123456789012345678"}
```

Prints `kind` + scope per bound sensor, or "no sensors bound — warren observes
nothing here".

## How observation works

On a scheduler tick the bound sensors poll for new messages since their last
**cursor** (last-seen id, persisted per binding) and hand them to the agent,
which writes/updates tasks and/or queues outward drafts. The cursor plumbing is
in place; the live Discord/WhatsApp/Jira adapters are still being wired (see
[`docs/planning/roadmap.md`](../../docs/planning/roadmap.md) Step 3). A fixture
sensor exercises the cursor logic in tests today.

For WhatsApp (unofficial API) the sensor depends on a docker-composed bridge —
see [../guides/docker-bridge.md](../guides/docker-bridge.md).

Step-by-step: [../guides/bind-sensors.md](../guides/bind-sensors.md).
