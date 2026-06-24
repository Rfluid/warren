---
task_id: 2026-06-24-003-remove-docker-sidecar-ui-cli-surface
result: success
ended: 2026-06-24
---

# Outcome

## Result
Done. The legacy **direct** docker-sidecar surface (raw `docker-compose.yml`-path
supervision) is removed from the UI, CLI, and engine. The **integrations** layer
(keyed by integration id) is the sole way to drive a bridge's docker lifecycle, and
it still uses `docker.rs` internally. MCP needed no change (already integration-only).
Workspace builds + tests are green.

## What shipped
- **CLI** (`warren-cli/src/main.rs`): removed `warren docker {up,down,restart,status}`
  (variant, `DockerCmd`, dispatch, handler). `warren integration …` is the replacement.
- **Engine** (`warren-core/src/engine.rs`): removed the `docker_{up,down,restart,status}`
  passthroughs.
- **UI** (`warren-ui`): removed the "Docker sidecar" block in Sync & Health, the
  `docker_btn` helper, the `compose_path` field, and `AppState::docker()`. Renamed
  `DockerOp` → `LifecycleOp` (drives the Integrations pane only).
- **Kept**: `docker.rs` (now documented as the integration bridge's primitives),
  `integration.rs`, engine `integration_*`, the CLI `integration` group, the UI
  Integrations pane, and the read-only `integration_list`/`integration_status` MCP tools.
- **Docs**: deleted `manuals/cli/docker.md`; updated the manuals index, the desktop
  pane table (dropped docker from Sync & Health, added an Integrations row), the two
  `warren docker` escape-hatch notes, and retired the term "sidecar" across vision /
  architecture / glossary / mcp-servers / docker.rs. `last_verified` bumped to 2026-06-24.

## What was learned
- "docker sidecar" had two distinct meanings in this repo: the retired *direct*
  surface and the live *integrations* layer that wraps `docker.rs`. The split (keep
  the engine module, remove the direct surface) is the crux. See memory fact.
- The RTK cargo wrapper can serve cached "0 crates compiled" summaries; use
  `rtk proxy cargo …` to force real output when verifying a fresh edit.

## Follow-ups
- None required. `manuals/ui/desktop.md` is still missing **Feed** and **Agents**
  pane rows (pre-existing, unrelated to this change) — worth a separate cleanup.
