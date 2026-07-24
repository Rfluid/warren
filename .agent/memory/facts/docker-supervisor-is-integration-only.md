---
id: docker-supervisor-is-integration-only
type: fact
title: docker lifecycle is integration-driven only — there is no raw `warren docker` surface
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
discovered: 2026-06-24
source_task: 2026-06-24-003-remove-docker-sidecar-ui-cli-surface
source_refs:
  - path: crates/warren-core/src/docker.rs
  - path: crates/warren-core/src/integration.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-ui/src/app/state.rs
owner: "@rfluid"
confidence: high
tags: [docker, integrations, cli, ui]
---

# docker lifecycle is integration-driven only — there is no raw `warren docker` surface

## What
`warren-core/src/docker.rs` (up/down/restart/status over a compose file) is an
internal primitive driven **only** by `integration.rs`, keyed by integration id.
The old *direct* surface that took a raw `docker-compose.yml` path — the
`warren docker …` CLI group, the engine `docker_{up,down,restart,status}`
passthroughs, and the desktop "Docker sidecar" block in Sync & Health — was
removed. Lifecycle now goes exclusively through the integrations layer (see the
`integration-contract` pattern): `warren integration {up,down,restart,status}` /
the **Integrations** pane / the read-only `integration_list` + `integration_status`
MCP tools. The UI enum is `LifecycleOp` (was `DockerOp`).

## Why it matters
`docker.rs` still exists and shells out to `docker compose`, so it looks like a
standalone capability — but it has no user-facing entry point of its own and must
not get one. Re-adding a raw `warren docker <compose-path>` command (or a UI field
for it) would resurrect the retired sidecar surface, bypass the manifest as the
single source of truth, and key lifecycle by path instead of id. The word
"sidecar" is also retired in favor of "bridge integration".

## How to apply
When touching docker/bridge lifecycle: add to `integration.rs` + the
`integration` CLI/UI/MCP surfaces, never a raw-path command. Treat `docker.rs` as
private plumbing behind `kind = "bridge"`. A `direct` integration has no docker at
all — don't assume integration == docker.
