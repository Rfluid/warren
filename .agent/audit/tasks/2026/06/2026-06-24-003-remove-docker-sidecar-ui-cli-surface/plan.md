---
task_id: 2026-06-24-003-remove-docker-sidecar-ui-cli-surface
last_updated: 2026-06-24T17:34:39Z
---

# Plan

## Context
The direct "docker sidecar" surface (raw `docker-compose.yml`-path supervision) is
superseded by the **integrations** layer (`integrations/<id>/integration.toml`,
`integration.rs`), which keys lifecycle by integration id and still drives
`crate::docker` internally for `kind = "bridge"`. The legacy direct surface is now
redundant and confusing.

## Approach — remove the legacy *direct* surface, keep the integrations layer
Remove:
- **UI** (`warren-ui`): the "Docker sidecar" block in the Sync & Health pane, the
  `docker_btn` helper, the `compose_path` text field, and `AppState::docker()`.
- **CLI** (`warren-cli`): the `Docker(DockerCmd)` subcommand, `DockerCmd`, its
  dispatch arm, and the `docker()` handler.
- **Engine** (`warren-core`): the `docker_{up,down,restart,status}` passthroughs
  (dead once CLI+UI callers go).

Keep (the new approach, unchanged): `docker.rs` (still used by `integration.rs`),
`integration.rs` + engine `integration_*`, CLI `warren integration …`, the UI
**Integrations** pane, and MCP `integration_list`/`integration_status` (already the
only docker-adjacent MCP tools — nothing to remove at the MCP layer).

Incidental: rename `DockerOp` → `LifecycleOp` (now only drives `integration_op`;
"Docker" is the retired term and wrong for `direct` integrations — variant names
unchanged). Update docs that document the removed surface and retire the word
"sidecar" in wording. Leave the untracked top-level `README.md` roadmap.

## Success criteria
- `cargo build` (workspace) + `cargo build -p warren-ui` (desktop feature) clean.
- `cargo test` green.
- `grep -rn "warren docker|docker_up|DockerOp|compose_path" crates/` shows only the
  integration internals (`integration.rs::compose_path`).
- Doctor / integration lifecycle behavior unchanged.

## Risks
- `DockerOp` is shared with `integration_op`; the rename must update the
  Integrations pane call sites (compiler-checked).
- Doc edits must not alter still-true statements about bridges being docker composes
  under integrations — only retire the *direct-surface* claims and the word "sidecar".
