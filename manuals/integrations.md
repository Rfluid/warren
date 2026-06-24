---
title: "Integrations — declare, spawn, and health-check service adapters"
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-core/src/integration.rs
  - path: crates/warren-core/src/docker.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-types/src/lib.rs
owner: "@rfluid"
tags: [manuals, integrations, docker, bridge, mcp]
---

# Integrations

An **integration** gives warren the ability to observe and act on one external
service (WhatsApp, Discord, Jira, a Postgres…), always behind the approval gate.
You declare it once in `integrations/<id>/integration.toml`; warren reads that
manifest to wire the MCP proxy, supervise any docker bridge, and health-check it.

> Design + contract: [`docs/engineering/integrations.md`](../docs/engineering/integrations.md).
> Bridge deep-dive (why a split bridge/shim): [`guides/docker-bridge.md`](guides/docker-bridge.md).

## Two kinds

- **direct** — an official, stateless-friendly API. Just an MCP server warren
  launches per call. No docker.
- **bridge** — a stateful / unofficial service (WhatsApp Web). An always-on
  docker **bridge** holds the live session; a reconnect-safe **shim** (the MCP
  warren launches) fronts it over localhost HTTP.

## The manifest

`integrations/<id>/integration.toml` is the single source of truth — warren
derives the `.mcp.json` wiring from it (don't hand-edit `.mcp.json`):

```toml
[integration]
id           = "whatsapp"
display_name = "WhatsApp"
kind         = "bridge"          # "bridge" | "direct"

# present only for kind = "bridge"
[bridge]
compose    = "docker-compose.yml"             # relative to this dir
container  = "vendeai-whatsapp-bridge"
health_url = "http://127.0.0.1:8080/health"   # localhost only; { ok, ready, detail }

[shim]
command = "node"                              # the MCP warren registers
args    = ["integrations/whatsapp/shim/index.js"]
env     = { BRIDGE_URL = "http://localhost:8080" }

[tools]
approval   = ["send_message"]    # outward tools → gated as approvals
scope_dims = ["chats"]           # enforceable scope dimensions
scope      = { chats = ["554784570352@s.whatsapp.net"] }  # allow-list
```

For a `direct` integration drop the `[bridge]` table and point `[shim]` at the
official MCP launch (e.g. `command = "npx"`).

## Lifecycle

```bash
warren integration list    <ws>           # every integration + kind + live health
warren integration up       <ws> <id>      # bridge: docker compose up -d; direct: no-op
warren integration down     <ws> <id>      #   compose down — stop + remove the container
warren integration start    <ws> <id>      # bridge: compose start — resume a stopped container; direct: no-op
warren integration stop     <ws> <id>      #   compose stop — suspend, keep the container + session
warren integration restart  <ws> <id>
warren integration status   <ws> <id>      # the two-layer health JSON
warren integration sync     <ws>           # regenerate .mcp.json from the manifests
```

`up` also (re)derives the integration's `.mcp.json` `warrenServers` entry from the
manifest, so the proxy stays consistent. Two axes: `up`/`down` **create vs. remove**
the container; `start`/`stop` **resume vs. suspend** it without removing it — so a
bridge's live session (a paired login, an open socket) survives a `stop`, and `start`
brings it back without the cold-start cost of a fresh `up`. In the desktop UI the same
lives in the **Integrations** pane (per-row Up / Down / Start / Stop / Restart / Probe
+ Refresh).

## Health — two layers

`warren integration status` reports both:

1. **Container liveness** — is the bridge service up (`docker compose ps`)?
2. **Application readiness** — `GET health_url` returns `{ ok, ready, detail }`.
   `ready` means the integration can actually work now (session paired / socket
   connected) — not merely that a process is running.

An integration is **healthy** when (direct: its MCP command resolves on PATH) or
(bridge: container running **and** `/health` reachable **and** `ready == true`).
A bridge that's up but logged out reports unhealthy with the reason in `detail`.

> Bridges must serve `GET /health → { ok, ready, detail }`. The legacy
> `{ connected, user }` shape is still accepted (`connected`→`ready`,
> `user`→`detail`) so an un-migrated image keeps reporting.

## Verify

```bash
warren doctor check <ws>
```

Doctor adds per-integration checks: the manifest parses, its `.mcp.json` wiring
matches the manifest (deterministic fix regenerates it), `scope_dims` are
enforceable, and a health line. Authoring a new bridge end to end (compose, shim,
session bootstrap) is covered in [`guides/docker-bridge.md`](guides/docker-bridge.md).
