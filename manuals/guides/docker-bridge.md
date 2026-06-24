---
title: "Guide: docker bridges (authoring an always-on bridge + MCP shim)"
status: current
version: 0.3.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-core/src/mcp_client.rs
    sha_at_verify: aae693d
  - path: crates/warren-mcp/src/proxy.rs
    sha_at_verify: e09b89c
  - path: crates/warren-core/src/docker.rs
    sha_at_verify: d5bd97b
  - path: crates/warren-core/src/integration.rs
owner: "@rfluid"
tags: [manuals, guide, docker, bridge, whatsapp, mcp]
---

# Docker bridges

How to integrate a service that needs a **local, long-running connection** — the
canonical case being an unofficial-API messenger like WhatsApp. Warren supervises the
connection as a docker compose and fronts it through the MCP proxy gate.

> Supervisor design: [`crates/warren-core/src/docker.rs`](../../crates/warren-core/src/docker.rs).
> Proxy gate: [`docs/engineering/mcp-proxy.md`](../../docs/engineering/mcp-proxy.md).
> Reference implementation: the `vendeai` workspace `integrations/whatsapp/` (Baileys).
>
> **Declare the integration in `integration.toml`** so warren can spawn + health-check
> it as a unit (`warren integration up/status`, the Integrations pane). This guide is
> the *bridge authoring* deep-dive; the contract + manifest schema + lifecycle live in
> [`../integrations.md`](../integrations.md) and
> [`docs/engineering/integrations.md`](../../docs/engineering/integrations.md).

## Why a bridge

Official APIs (Discord, Jira, e-mail) connect directly — register their MCP and you're
done. Unofficial ones (WhatsApp) need a local process that holds a **stateful, paired
session** (QR login, a websocket that must stay up). Warren runs that process as a
docker compose it can `up`/`down`/`restart`/`status`, so the integration's lifecycle is
under the orchestrator, not something you babysit by hand.

## The one hard constraint — warren's proxy is stateless

Warren re-spawns the upstream MCP **for every read and every approved send**, makes one
call, and kills it (see
[`mcp_client.rs`](../../crates/warren-core/src/mcp_client.rs) and
[`proxy.rs`](../../crates/warren-mcp/src/proxy.rs)). There is **no** persistent upstream
process held open across a session.

So a stateful connection **cannot live in the MCP server** you register: it would
reconnect on every call (seconds of handshake each), accumulate no history, and a second
spawn (e.g. an approved send firing while a read is in flight) would collide with the
first on the same session. The shim must be **reconnect-safe**: cheap to spawn, holds no
live connection.

The answer is a **split**:

```
agent ── warren-mcp proxy <id> ──> shim  (the registered MCP command; HOST; one-shot
                                    │      per call; HTTP only → reconnect-safe)
                                    ▼
                       bridge  (DOCKER, warren-supervised, always-on)
                       ├─ the single live connection / session
                       ├─ persists session + history to a gitignored volume
                       └─ a tiny REST API on 127.0.0.1 (localhost only)
```

- **bridge** = the only live socket. Always-on. Persists its session + recent data.
  Exposes a minimal localhost REST API.
- **shim** = the MCP command warren launches. Stateless. Translates MCP tool calls into
  HTTP calls to the bridge. No socket → safe to spawn per call and re-spawn on approve.

## Authoring checklist

A bridge integration is correct when **all** of these hold:

1. **Live connection lives in the bridge** (docker compose), never in the shim.
2. **Shim is reconnect-safe**: only HTTP to the bridge, no persistent connection, fast
   startup. (`mcp_client.rs` re-spawns it per call.)
3. **Bridge binds localhost only** (`127.0.0.1:PORT`) — never expose a send API to the
   network.
4. **Session + data persist to a gitignored volume**; secrets/PII never enter git
   (invariant 4). Only ids belong in the synced `.mcp.json` (it's portable).
5. **Tool arg names map to enforceable scope dimensions** so warren can restrict
   conversations: `chats` ← `chat`/`chat_id`/`chat_jid`/`jid`/`recipient`/`to`;
   `channels` ← `channel`/`channel_id`/`channel_jid`. Name your send/read args to match,
   or scope can't be enforced (it becomes advisory — `warren doctor` flags it).
6. **Outward tools are classified** into `approval_tools` (fail closed: if unsure a tool
   acts outward, gate it).
7. **`warren doctor check <ws>` is green**: proxied, gated, scoped, command on PATH.

## Recipe

```text
integrations/<service>/
  integration.toml        # the contract: kind, bridge, shim, tools (source of truth)
  docker-compose.yml      # supervises the bridge (warren integration up …)
  bridge/                 # the always-on connection holder
    Dockerfile
    index.*               # connect + persist + localhost REST
  shim/                   # the MCP command warren launches (stateless)
    index.*               # MCP stdio server → bridge REST
  setup.sh                # fetch/install deps; prep the store dir
  README.md               # incl. a "new device" bootstrap
```

1. **Build the bridge**: open the live connection, persist session + recent messages to a
   mounted volume, serve a small REST API (`/health`, list, send, …) on `127.0.0.1`.
2. **Build the shim**: an MCP stdio server whose tools are thin HTTP calls to the bridge.
   Name send/read args for the scope dimension (step 5 above).
3. **Compose**: build the bridge, publish `127.0.0.1:PORT:PORT`, mount a gitignored
   `store/`, add a healthcheck. `build.network: host` if the image build needs the
   package registry.
4. **Declare + wire**: write `integrations/<service>/integration.toml` (schema in
   [`../integrations.md`](../integrations.md)) with the `[shim]` launch and `[tools]`
   approval/scope, then derive the `.mcp.json` wiring:
   ```bash
   warren integration sync <ws>     # manifest → .mcp.json warrenServers (the source of truth)
   ```
   Use an **absolute** runtime path in `[shim].command` if it lives under a version
   manager (nvm/asdf) — the proxy's PATH may not include it. (The older
   `warren mcp add`/`warren mcp wrap` path still works for one-off MCPs.)
5. **Spawn + verify**:
   ```bash
   warren integration up     <ws> <id>
   warren integration status <ws> <id>
   warren doctor check       <ws>
   ```
   `warren docker {up,down,restart,status} <compose-path>` remains as a low-level
   escape hatch.

Requires `docker` (with the `compose` plugin) on `PATH`. In the desktop UI, lifecycle
lives in the **Sync & Health** pane; approvals in the **Approvals** pane.

## Changing scope later

`warren mcp wrap <ws> <id> --scope '{…}'` updates the wrap policy **in place** (no
remove/re-add). Scope is enforced by a warren build with the proxy `check_scope` — the
`mcp.scope.<id>` line in `warren doctor` is the tell. If it's absent, reinstall
(`just install`).

## Reference implementation — WhatsApp (Baileys)

`warren-workspaces-vendeai` `integrations/whatsapp/` is a complete worked example:
always-on Baileys bridge (single WhatsApp-Web socket, persists session + messages, REST
on `:8080`) + a one-shot node MCP shim (`search_contacts`, `list_chats`, `list_messages`,
gated `send_message`).

**Lesson — pick a library that tracks the protocol version.** The first attempt used a
whatsmeow Go bridge; WhatsApp rejected its pinned client version
(`Client outdated (405)`) and it could never pair. Baileys calls
`fetchLatestBaileysVersion()` at startup, so it follows WhatsApp's periodic forced
version bumps. When choosing a bridge library, prefer one that fetches the current
protocol version at runtime over one with a hardcoded version.

## New device

The committed integration files are portable, but two things are **machine-local and not
in git**, so each device repeats them:

- the **warren registry** (`$WARREN_HOME`): the MCP launch command/env + wrap scope (the
  synced `.mcp.json` only holds the `warren-mcp proxy <id>` stub). Re-run `warren mcp
  add` + `warren mcp wrap`.
- the **session** (the gitignored `store/`): each device pairs its own session (re-scan
  the QR).

See the integration's `README.md` for the exact bootstrap.

> Unofficial bridges (e.g. WhatsApp) are for **personal use**; mind the ToS/ban risk
> (open question Q4).
