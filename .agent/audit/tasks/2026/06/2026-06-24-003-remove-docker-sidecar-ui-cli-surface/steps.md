---
task_id: 2026-06-24-003-remove-docker-sidecar-ui-cli-surface
---

# Steps

1. Mapped the surface. `grep` for `docker|sidecar|integration|bridge` showed two
   layers: the legacy **direct** docker-sidecar surface (raw `docker-compose.yml`
   path) and the newer **integrations** layer (`integration.rs`, keyed by id).
   Confirmed the integrations layer fully covers list/up/down/restart/status/sync
   in both CLI and UI, and that `docker.rs` is still called by `integration.rs` —
   so the module stays; only the direct surface goes.

2. Confirmed the MCP layer is already clean: `warren-mcp/src/tools.rs` exposes only
   `integration_list` / `integration_status` (read-only) — no docker tools to
   remove. So "support at MCPs" needed no change.

3. Removed the direct surface:
   - CLI (`warren-cli/src/main.rs`): `Docker(DockerCmd)` variant, `DockerCmd` enum,
     dispatch arm, `docker()` handler.
   - Engine (`warren-core/src/engine.rs`): the `docker_{up,down,restart,status}`
     passthroughs (dead once CLI+UI callers were gone). Kept `Path` import (still
     used elsewhere).
   - UI (`warren-ui`): the "Docker sidecar" block in `render_health`, the
     `docker_btn` helper, the `compose_path` `TextInput` field + initializer, and
     `AppState::docker()`.

4. Renamed `DockerOp` → `LifecycleOp` (state.rs) — it now drives only
   `integration_op`, and "Docker" is both the retired term and wrong for a
   `direct` integration. Updated the 4 Integrations-pane call sites + the import in
   app.rs. Variant names unchanged. Compiler-checked.

5. Verified: `cargo check`/`test` green for warren-core (41), warren-types (9),
   warren-cli, warren-mcp; `cargo check -p warren-ui` (desktop) clean; `-p warren-ui
   --no-default-features` (text dashboard) clean. (Used `rtk proxy cargo …` because
   the RTK wrapper was serving cached summaries.)

6. Docs: deleted `manuals/cli/docker.md` + its index row; fixed the Sync & Health
   pane description and added the missing **Integrations** pane row in
   `manuals/ui/desktop.md`; removed the `warren docker … escape hatch` notes in
   `docs/engineering/integrations.md` and `manuals/guides/docker-bridge.md` (and
   pointed the latter's UI-lifecycle line at the Integrations pane); retired the
   word "sidecar" in `vision.md`, `architecture.md`, `glossary.md`,
   `manuals/mcp-servers.md`, and the `docker.rs` module doc. Bumped `last_verified`
   (and `last_updated`) on every touched doc to 2026-06-24.

   Left `README.md` (untracked top-level roadmap) alone — no explicit reference to
   the removed surface; the "Docker supervisor" item is still accurate via the
   integrations layer.

7. `doc-staleness.py`: `0 missing`; the 203 "drift" lines are pre-existing
   repo-wide `sha_at_verify` recommendations, none from this change.
