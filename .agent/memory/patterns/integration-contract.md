---
id: integration-contract
type: pattern
title: Integrations are declared in integration.toml; warren derives .mcp.json + probes two-layer health
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
discovered: 2026-06-24
source_task: 2026-06-23-002-structured-docker-bridge-integration-contract
source_refs:
  - path: crates/warren-core/src/integration.rs
  - path: crates/warren-types/src/lib.rs
  - path: docs/engineering/integrations.md
owner: "@rfluid"
confidence: high
tags: [integrations, docker, bridge, mcp, doctor]
---

# Integration contract

## What
An integration is a first-class unit declared in `integrations/<id>/integration.toml`
(`[integration] [bridge] [shim] [tools]`). The manifest is the **single source of
truth**: `warren integration sync` derives the `.mcp.json` `warrenServers.<id>` entry
(`Integration::to_mcp_server`), and `integration.derived-mcp.<id>` in doctor flags
drift (deterministic fix regenerates). Health is two-layer — container liveness
(`docker compose ps`) **and** an app-readiness GET (`/health → { ok, ready, detail }`,
where `ready` = session live, not just process up). `kind = "direct"` skips docker.

## Why it matters
Before this, an integration was an ad-hoc bundle (dir convention + hand-authored
`.mcp.json` `warrenServers` + a compose path) and "health" was only `docker ps`. The
manifest removes the parallel hand-kept `.mcp.json` and lets warren enumerate/spawn/
health-check uniformly. The readiness layer is what distinguishes a paired bridge from
a logged-out one.

## How to apply
- New integration → write `integration.toml`, then `warren integration sync <ws>`;
  never hand-edit `.mcp.json` `warrenServers`.
- Bridge `/health` must return `{ ok, ready, detail }` (legacy `{ connected, user }`
  is still read as an alias — see [[warren-mcp-proxy-gate]]).
- The readiness probe is a **hand-rolled blocking HTTP/1.0 GET over `TcpStream`**
  (localhost, `Connection: close` → read-to-EOF body) — do NOT add an async HTTP
  crate; matches the repo's hand-rolled `expand_env` ethos.
- Probe is heavy (docker + HTTP), so load it **lazily** in the UI (pane open / Refresh
  / after a lifecycle op), never inside `reload()`.
- Adding a workspace-setup feature still means adding a doctor check (see
  [[doctor-extensibility]]).
