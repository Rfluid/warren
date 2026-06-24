---
task_id: 2026-06-23-002-structured-docker-bridge-integration-contract
---

# Steps

- Explored current state: integration = ad-hoc bundle (dir convention +
  `docker-compose.yml` + `bridge/` + `shim/` + hand-authored `.mcp.json`
  `warrenServers`). No first-class type. `docker.rs` keys lifecycle by compose
  *path*. Health = `docker compose ps` only; vendeai bridge already serves
  `/health -> {ok,connected,user}` but warren never probes it.
- Read reference impl: `warren-workspaces-vendeai/integrations/whatsapp/`
  (compose binds `127.0.0.1:8080`, store gitignored, bridge `0.0.0.0` internal,
  shim one-shot MCP -> bridge REST; tools `search_contacts/list_chats/
  list_messages/send_message`, `send_message` gated, scope `chats`).
- Surfaced 4 design forks to user; all resolved to recommended: new
  `integration.toml` manifest; two-layer health; docs page + UI pane;
  first-class `warren integration` verbs; `.mcp.json` derived from manifest.
- Phase 1 (spec) written: `docs/engineering/integrations.md` — role/goal, the
  contract (`integration.toml` schema), derivation to `.mcp.json`, lifecycle
  verbs, two-layer health (`/health -> {ok,ready,detail}`), doctor checks.
- Linked the new doc from `docs/README.md` engineering table; refreshed its
  frontmatter dates.
- Phase 2 (types): `Integration`/`IntegrationMeta`/`IntegrationKind`/`BridgeSpec`/
  `ShimSpec`/`ToolsSpec` + `IntegrationHealth`/`ContainerStatus`/`AppReadiness` in
  `warren-types`; `Integration::to_mcp_server` derives the wrapped `McpServer`.
- Phase 3 (core): new `integration.rs` — discover/load/validate manifests, two-layer
  `health()` (docker ps + hand-rolled localhost HTTP/1.0 GET, no new HTTP dep),
  `derive_server`/`drifts`/`sync_mcp`. Added `toml = "0.8"` to warren-core. Engine:
  `list/get_integration`, `integration_up/down/restart`, `integration_health(_all)`,
  `sync_integrations`. 5 unit tests, all green.
- Phase 4 (surfaces): CLI `warren integration list/up/down/restart/status/sync`;
  read-only MCP tools `integration_list`/`integration_status` (reachable globally via
  the per-workspace router).
- Phase 5 (doctor): `check_integrations` — `integration.derived-mcp.<id>` (drift,
  deterministic fix = sync), `integration.scope-dims.<id>`, `integration.health.<id>`;
  malformed manifest → single hard fail.
- Phase 6 (page): `manuals/integrations.md` (user-facing) + indexed in manuals README;
  desktop `Pane::Integrations` (lazy probe on open, per-row Up/Down/Restart/Probe +
  Refresh). Updated `guides/docker-bridge.md` to the manifest path.
- Vendeai migration: added `integrations/whatsapp/integration.toml`; migrated bridge
  `/health` to `{ ok, ready, detail }` (kept `connected`/`user` aliases). Validated
  end-to-end against the live workspace: `integration list/status/sync` work, doctor
  shows `integration.derived-mcp.whatsapp` ✔ (no drift) + healthy via legacy alias.
- `cargo build --workspace` + `cargo test --workspace` green; clippy clean (all crates).
