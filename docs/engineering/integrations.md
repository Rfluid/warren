---
title: "Warren — integrations (the contract: role, lifecycle, health)"
status: current
version: 0.2.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-core/src/integration.rs
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-core/src/docker.rs
  - path: crates/warren-core/src/mcp_file.rs
  - path: crates/warren-core/src/doctor.rs
  - path: crates/warren-types/src/lib.rs
  - path: crates/warren-mcp/src/proxy.rs
  - path: manuals/integrations.md
  - path: manuals/guides/docker-bridge.md
owner: "@rfluid"
tags: [docs, architecture, integrations, docker, bridge, mcp]
---

# Integrations

> **Status: implemented** (2026-06-24). Defines what an integration *is* and the
> contract it satisfies so warren treats one as a first-class unit it can
> enumerate, spawn, and health-check ([`integration.rs`](../../crates/warren-core/src/integration.rs),
> `warren integration …`, the desktop **Integrations** pane).
>
> Builds on the proxy gate ([`mcp-proxy.md`](mcp-proxy.md)) and the docker
> supervisor ([`docker.rs`](../../crates/warren-core/src/docker.rs)). The hands-on
> usage page is [`manuals/integrations.md`](../../manuals/integrations.md); the
> bridge deep-dive is [`manuals/guides/docker-bridge.md`](../../manuals/guides/docker-bridge.md).

## What an integration is

An **integration** is a *bounded adapter* that gives warren observe/act capability
over exactly **one** external service (WhatsApp, Discord, Jira, a Postgres, …).

It is never a trusted insider. Every tool an integration exposes flows through the
**MCP proxy gate**: reads pass through (scoped); outward/destructive tools become
[`ApprovalRequest`]s the human must clear. The integration is the *adapter*; warren
remains the source of truth for **scope** and the **approval gate**.

### Role

- Translate an external service's API into MCP tools warren can call.
- Hold whatever live state that service needs (a paired session, a websocket),
  **isolated** from warren's stateless proxy.
- Declare its own surface (tools, which gate, which scope dimensions) so warren can
  wire the proxy and approvals without bespoke per-service code.

### Goal — what warren must be able to do

The contract exists so warren can, for any integration, **uniformly**:

1. **Enumerate** — list a workspace's integrations and their declared surface.
2. **Spawn** — bring one up by id (start the bridge for `bridge` kind; a no-op for
   `direct`), and tear it down / restart it.
3. **Check health** — answer "is this integration actually working right now?" with
   a two-layer probe (container liveness **and** application readiness), not just
   "is a process running".
4. **Know its surface** — derive the proxy + approval wiring (`.mcp.json`
   `warrenServers`) from the integration's declaration, so there is one source of
   truth instead of a hand-kept parallel file.

Anything an integration must do to satisfy 1–4 is **the contract** below.

## Two kinds

| kind     | when                                              | shape                                                                 |
| -------- | ------------------------------------------------- | --------------------------------------------------------------------- |
| `direct` | official, stateless-friendly API (Discord, Jira)  | just an MCP server warren launches per call                           |
| `bridge` | stateful / unofficial (WhatsApp Web)              | always-on **bridge** (docker) + reconnect-safe **shim** (host MCP)    |

`bridge` exists because **warren's proxy is stateless**: it re-spawns the upstream
MCP for every read and every approved send, then kills it
([`mcp_client.rs`](../../crates/warren-core/src/mcp_client.rs),
[`proxy.rs`](../../crates/warren-mcp/src/proxy.rs)). A live, paired session therefore
**cannot** live in the launched MCP — it would re-handshake per call and two spawns
would collide on one session. The split puts the single live socket in an always-on
docker `bridge` and makes the launched `shim` a stateless HTTP client of it. See
[`manuals/guides/docker-bridge.md`](../../manuals/guides/docker-bridge.md) for the
full rationale.

## The contract: `integration.toml`

Each integration declares itself in `integrations/<id>/integration.toml`. This is
the **single source of truth**: warren derives the `.mcp.json` `warrenServers` entry
(the proxy + wrap policy) from it, supervises the bridge from it, and health-probes
from it. A hand-edited `.mcp.json` is no longer authored — doctor flags drift.

```toml
[integration]
id           = "whatsapp"        # short id; also the proxy entry name + MCP id
display_name = "WhatsApp"
kind         = "bridge"          # "bridge" | "direct"

# --- present only when kind = "bridge" -------------------------------------
[bridge]
compose    = "docker-compose.yml"               # relative to the integration dir
container  = "vendeai-whatsapp-bridge"          # for log/ps correlation
health_url = "http://127.0.0.1:8080/health"     # localhost-only readiness probe

# --- the MCP command warren registers (the shim, for a bridge) -------------
[shim]
command = "node"                 # bare name (PATH) or path relative to workspace root
args    = ["integrations/whatsapp/shim/index.js"]
env     = { BRIDGE_URL = "http://localhost:8080" }

# --- the proxy/approval surface --------------------------------------------
[tools]
approval   = ["send_message"]    # outward/destructive -> gated as approvals
scope_dims = ["chats"]           # enforceable scope dimensions (see below)
```

For `kind = "direct"` the `[bridge]` table is omitted and `[shim]` carries the
official MCP launch (e.g. `command = "npx"`).

### Field contract

- **`integration.id`** — matches the directory name and becomes the `.mcp.json`
  proxy entry name and MCP server id. Stable; renaming is a remove + re-add.
- **`bridge.health_url`** — MUST bind localhost (`127.0.0.1`). Warren GETs it for
  the readiness layer (below). Required for `bridge`, forbidden for `direct`.
- **`bridge.compose`** — the file warren passes to `docker compose up/down/restart/ps`
  ([`docker.rs`](../../crates/warren-core/src/docker.rs)).
- **`shim.command` / `args` / `env`** — warren derives the `warrenServers` launch
  from these. Relative `args` resolve against the **workspace root** (the child's
  cwd), matching today's `McpServer` semantics.
- **`tools.approval`** — outward tools. Fail closed: if unsure a tool acts outward,
  list it. These become the wrap policy's `approval_tools`.
- **`tools.scope_dims`** — which scope dimensions warren can enforce on this
  integration's tools. Values reference the canonical dimension keys defined in
  [`warren-types` `SCOPE_DIMENSIONS`](../../crates/warren-types/src/lib.rs)
  (`chats`, `channels`, …) — the manifest names them, it does not redefine them.
  Tool arg names must map to those dimensions or scope is advisory only.

### Derivation: manifest → `.mcp.json`

Warren generates the workspace `.mcp.json` `warrenServers` + `mcpServers` proxy stub
from each `integration.toml`:

```
integration.toml [shim] + [tools]   →   .mcp.json  warrenServers.<id> = { command, args, env,
                                                       wrap: { approval_tools, read_tools, scope } }
integration.id                       →   .mcp.json  mcpServers.<id> = { command: "warren-mcp",
                                                       args: ["proxy", "<id>"], env: { WARREN_WORKSPACE } }
```

Source of truth is the manifest (git-portable, declarative). The machine-local
registry still holds only what is genuinely per-device (resolved absolute runtime
paths, secrets/env supplied at `mcp add` time). Doctor reports any drift between the
manifest and the on-disk `.mcp.json`.

## Lifecycle (spawn / supervise)

Warren owns the lifecycle as a unit, keyed by id, instead of by raw compose path:

```
warren integration list      <ws>           # enumerate + declared surface + health
warren integration up         <ws> <id>      # bridge: docker compose up -d ; direct: no-op
warren integration down       <ws> <id>      #   compose down — stop + remove the container
warren integration start      <ws> <id>      # bridge: docker compose start ; direct: no-op
warren integration stop       <ws> <id>      #   compose stop — suspend, keep container + session
warren integration restart    <ws> <id>
warren integration status     <ws> <id>      # the two-layer health report (below)
```

Two lifecycle axes: `up`/`down` create vs. remove the container; `start`/`stop`
suspend vs. resume it without removing it, so a bridge's live session survives the
pause (cheaper than a `down`/`up` recreate).

These resolve the integration by id (glob `integrations/*/integration.toml`), then
delegate to the existing docker supervisor for `bridge` kind. Read-only
`integration_list` / `integration_status` are exposed as MCP tools so the agent can
observe (never spawn — lifecycle is human-driven, via CLI/UI).

## Health (two-layer)

"Running" is not "working": a WhatsApp bridge container can be up while its session
is logged out. Warren's health for an integration is therefore two layers:

1. **Container liveness** — `docker compose ps --format json`
   ([`docker.rs`](../../crates/warren-core/src/docker.rs)). Is the bridge service
   up and not restarting? (`direct` integrations skip this layer.)
2. **Application readiness** — HTTP GET `bridge.health_url`, expecting:

   ```json
   { "ok": true, "ready": true, "detail": "paired as +55…" }
   ```

   - **`ok`** — the bridge process is serving (REST up).
   - **`ready`** — the integration can actually do its job *now* (session paired /
     socket connected). This is the field that distinguishes "alive" from "dead
     session". Bridges MUST report it honestly.
   - **`detail`** — human-readable status for the UI / `doctor` line.

**Verdict:** an integration is **healthy** ⇔ (kind `direct`: MCP command resolves on
PATH) OR (kind `bridge`: container live **AND** `/health` reachable **AND**
`ready == true`). Anything else is degraded, with `detail` explaining why.

> Migration note: the reference WhatsApp bridge currently returns
> `{ ok, connected, user }` (`integrations/whatsapp/bridge/index.js`). The contract
> renames `connected → ready` and `user → detail`; keep `connected` as an alias for
> one release so a stale bridge image still reports.

## Doctor checks

`warren doctor check <ws>` ([`doctor.rs`](../../crates/warren-core/src/doctor.rs))
gains per-integration checks, driven off the manifest rather than ad-hoc `.mcp.json`
inspection:

- **`integration.manifest.<id>`** — `integration.toml` parses and is internally
  consistent (bridge ⇒ `[bridge]` present + `health_url` localhost; direct ⇒ no
  `[bridge]`). Deterministic.
- **`integration.derived-mcp.<id>`** — the on-disk `.mcp.json` `warrenServers.<id>`
  matches what the manifest derives (drift detector). Deterministic fix: regenerate.
- **`integration.health.<id>`** — the two-layer probe above. Informational
  (a stopped integration is not an error).
- The existing `mcp.no-unwrapped-outward.<id>`, `mcp.scope.<id>`,
  `mcp.upstream-on-path.<id>` checks now read their inputs from the manifest.

## Where this is documented

- **This page** — the contract + design (engineering audience).
- **`manuals/integrations.md`** (Phase 6) — user-facing: author an integration, the
  lifecycle verbs, health, troubleshooting. Subsumes the bridge deep-dive currently
  in `manuals/guides/docker-bridge.md` (kept as the bridge section).
- **UI** — a `Integrations` pane (sibling of *Sync & Health*) listing each
  integration with its kind, container state, `ready` dot, and `detail`.

## Open questions

- **Q-int-1** — *resolved: derive.* The manifest wins; `warren integration sync`
  regenerates `.mcp.json` `warrenServers`, and `integration.derived-mcp.<id>`
  flags drift (deterministic fix regenerates).
- **Q-int-2** — should `direct` integrations even get an `integration.toml`, or stay
  plain `.mcp.json` `mcpServers` entries? (Bridges clearly need the manifest; direct
  ones gain only uniform enumeration.) Open.
- **Q-int-3** — health probe cadence: today on-demand (`status`/doctor/UI Refresh +
  lazy load on opening the pane). A background poll feeding the pane is deferred.
