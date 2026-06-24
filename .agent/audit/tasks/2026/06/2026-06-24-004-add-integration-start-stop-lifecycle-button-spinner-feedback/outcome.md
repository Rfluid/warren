---
task_id: 2026-06-24-004-add-integration-start-stop-lifecycle-button-spinner-feedback
result: success
ended: 2026-06-24T17:56:31Z
---

# Outcome

## Result
Shipped `start`/`stop` as the soft suspend/resume counterpart to `up`/`down`
across core, CLI, and UI, plus refresh-style spinner feedback on every
Integrations-pane lifecycle button.

## What shipped
- `warren-core/docker.rs`: `stop()` (`compose stop`) / `start()` (`compose start`).
- `warren-core/integration.rs`: `stop()` / `start()` (no-op for `direct`).
- `warren-core/engine.rs`: `integration_stop()` / `integration_start()`.
- `warren-cli/main.rs`: `warren integration stop|start <ws> <id>`.
- `warren-ui`: `LifecycleOp::{Start,Stop}` + `slug()`; `integration_op` arms;
  `inflight_integrations` map; `start_integration_op` + `int_button`; Start/Stop
  buttons in `render_integrations`. Buttons now: Up · Down · Start · Stop ·
  Restart · Probe (Probe-only for `direct`).
- Verified green: `cargo check --workspace`, `cargo clippy -p warren-ui`,
  `cargo test -p warren-core integration` (5 passed).
- Docs: added `stop`/`start` to `manuals/integrations.md`,
  `docs/engineering/integrations.md`, and `manuals/guides/docker-bridge.md`
  (the two-axis framing + UI button list). `doc-staleness.py` clean for these.

## What was learned
- Lifecycle has two distinct axes — exists (`up`/`down`) vs. running
  (`start`/`stop`). For a `bridge` that holds a live session, `stop`/`start`
  avoids the cold-start/re-auth cost a `down`/`up` cycle incurs.
- Spinner feedback reuses the `start_refresh` pattern: flag -> notify -> spawn
  with a perceptibility floor -> run -> clear -> notify. The blocking op still
  runs on the main thread, so the spinner freezes during the op itself.

## Follow-ups
- Optional: run the lifecycle op off the main thread so the spinner animates for
  the full op (needs the engine reachable from a background task).
