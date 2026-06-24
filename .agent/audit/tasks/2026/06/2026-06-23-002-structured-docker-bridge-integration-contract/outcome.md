---
task_id: 2026-06-23-002-structured-docker-bridge-integration-contract
result: success
ended: 2026-06-24
---

# Outcome

## Result
All 6 phases shipped. Integrations are now a first-class, contract-driven concept:
declared in `integrations/<id>/integration.toml`, spawned + health-checked by warren
as a unit, with the `.mcp.json` wiring derived from the manifest. Workspace builds +
tests green; clippy clean; validated end-to-end against the live `vendeai` workspace.

## What shipped
- **Spec**: `docs/engineering/integrations.md` (now `status: current`), indexed in
  `docs/README.md`.
- **Types** (`warren-types`): `Integration` + `IntegrationMeta`/`Kind`/`BridgeSpec`/
  `ShimSpec`/`ToolsSpec`, `IntegrationHealth`/`ContainerStatus`/`AppReadiness`,
  `Integration::to_mcp_server` / `unknown_scope_dims`.
- **Core** (`warren-core`): `integration.rs` (discover/load/validate, two-layer
  `health`, `derive_server`/`drifts`/`sync_mcp`); `toml` dep; engine verbs.
- **CLI**: `warren integration list/up/down/restart/status/sync`.
- **MCP**: read-only `integration_list` / `integration_status`.
- **Doctor**: `integration.derived-mcp.<id>` (drift, deterministic fix),
  `integration.scope-dims.<id>`, `integration.health.<id>`.
- **Page**: `manuals/integrations.md` + desktop `Pane::Integrations`.
- **Vendeai**: `integrations/whatsapp/integration.toml`; bridge `/health` →
  `{ ok, ready, detail }` with `connected`/`user` back-compat aliases.

## What was learned
- Kept warren dependency-light: the readiness probe is a hand-rolled blocking
  HTTP/1.0 GET over `TcpStream` (localhost, `Connection: close` → read-to-EOF body),
  not a new async HTTP crate — matches the repo's existing hand-rolled `expand_env`.
- `docker compose ps --format json` is version-dependent (NDJSON vs array);
  `container_status` handles both.
- Health probe is intentionally lazy in the UI (on pane open / Refresh / after a
  lifecycle op), since it shells out to docker + HTTP — not run on every `reload()`.

## Follow-ups
- Q-int-2 (should `direct` integrations require a manifest) + Q-int-3 (background
  health poll) remain open — see `docs/engineering/integrations.md`.
- `docker compose build/restart` the live vendeai bridge to pick up the new
  `/health` shape (currently serving the old `{connected,user}` via the alias path).
- None of the warren-repo or vendeai changes are committed (left for the user).
