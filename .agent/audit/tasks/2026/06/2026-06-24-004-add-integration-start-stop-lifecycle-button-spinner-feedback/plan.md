---
task_id: 2026-06-24-004-add-integration-start-stop-lifecycle-button-spinner-feedback
last_updated: 2026-06-24T17:56:31Z
---

# Plan

## Approach
Two axes for integration lifecycle:
- `up`/`down` — create vs. remove the container (`docker compose up -d` / `down`).
- `start`/`stop` — resume vs. suspend without removing it (`docker compose
  start` / `stop`), so a bridge's expensive-to-establish live session survives.

Wire `stop`/`start` through all four layers, mirroring `down`/`up`:
1. `warren-core/docker.rs` — `stop()` / `start()` compose primitives.
2. `warren-core/integration.rs` — `stop()` / `start()` (no-op for `direct`).
3. `warren-core/engine.rs` — `integration_stop()` / `integration_start()`.
4. `warren-cli/main.rs` — `IntegrationCmd::Stop` / `Start` + handlers.
5. `warren-ui` — `LifecycleOp::Stop` / `Start`, `integration_op` arms, buttons.

Button spinner feedback (parity with the Refresh button's `start_refresh`):
- Track in-flight ops in `AppState.inflight_integrations: HashMap<String,
  LifecycleOp>` (id -> running op).
- New view method `start_integration_op`: set in-flight -> notify (spinner
  paints) -> spawn task with a 400ms floor -> run the blocking op -> clear ->
  notify. Re-clicks ignored while busy; cleared on workspace switch.
- New `int_button` builder: active op's button keeps its label + adds a spinner;
  the row's other buttons dim (opacity 0.4) + go inert; idle wires the click.

## Success criteria
- `cargo check --workspace`, `cargo clippy -p warren-ui`, `warren-core` tests green.
- `warren integration {stop,start} <ws> <id>` exist and call the new engine API.
- Pressing any integration lifecycle button shows an immediate spinner on that
  button and dims the rest until the op completes.

## Risks
- Concurrent task 2026-003 editing the same files -> paused UI/CLI until it landed.
- Blocking docker op runs on the main thread (same as `start_refresh`); the
  spinner paints + animates for the 400ms floor, then freezes during the op.
  Acceptable: matches the established pattern and is strictly better than the
  prior no-feedback behavior. A non-freezing version needs the engine off the
  main thread (out of scope).
