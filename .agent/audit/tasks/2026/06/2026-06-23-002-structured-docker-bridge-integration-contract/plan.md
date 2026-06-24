---
task_id: 2026-06-23-002-structured-docker-bridge-integration-contract
last_updated: 2026-06-23T21:49:20Z
---

# Plan

Make integrations a first-class, contract-driven concept. Today an integration is
an ad-hoc bundle (dir convention + `docker-compose.yml` + `bridge/` + `shim/` +
a hand-authored `.mcp.json` `warrenServers` entry); conventions live only in a
guide and nothing ties the pieces into a unit warren can enumerate, spawn, or
health-probe beyond `docker compose ps`.

## Approach

Phased. Phase 1 (this task's first deliverable) is spec only.

1. **Spec** — `docs/engineering/integrations.md`: role/goal of an integration +
   the contract (manifest schema, lifecycle verbs, two-layer health). No code.
2. **Types + parse** — `Integration`/`IntegrationKind`/`BridgeSpec`/
   `IntegrationHealth` in `warren-types`; toml load + `integrations/*/integration.toml`
   discovery in `warren-core`.
3. **Lifecycle + health** — engine `list/up/down/restart/health(ws,id)`; two-layer
   health (container liveness via `docker.rs` + bridge `/health` `ready`); migrate
   vendeai bridge `/health` to `{ ok, ready, detail }`.
4. **CLI + MCP** — `warren integration {list,up,down,restart,status}`; read-only
   `integration_list`/`integration_status` MCP tools.
5. **Doctor** — `integration.manifest.<id>` + `integration.health.<id>` checks;
   drive scope/outward checks off the manifest.
6. **Page** — `manuals/integrations.md` (user-facing) + `Pane::Integrations` UI.

## Decisions (from user, 2026-06-23)

- Manifest = new `integration.toml` per dir (single source of truth).
- Health = container liveness + app-readiness probe (`/health` `ready`).
- "Page" = docs page + UI pane.
- Integration is a first-class verb warren spawns (`warren integration up <id>`).
- `.mcp.json` `warrenServers` is **derived** from the manifest; doctor flags drift.

## Success criteria

- Phase 1: `docs/engineering/integrations.md` exists, defines role/goal + the
  contract (what warren must be able to do: enumerate, spawn, health-check, know
  surface), and specifies the `integration.toml` schema + `/health` shape.
- Frontmatter present with `source_refs` to the code the spec describes.

## Risks

- Manifest/`.mcp.json` drift if derivation lands before doctor check (Phase 2 vs 5).
- `/health` schema change touches the live vendeai bridge — keep `connected` alias
  during transition.
- Scope-dim mapping already lives in `warren-types` (`SCOPE_DIMENSIONS`); manifest
  `scope_dims` must reference, not duplicate, it.
