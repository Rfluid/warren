---
task_id: 2026-06-24-004-add-integration-start-stop-lifecycle-button-spinner-feedback
---

# Steps

- Mapped the integration lifecycle end to end (Explore): `docker.rs` compose
  primitives -> `integration.rs` (no-op for `direct`) -> `engine.rs` ->
  CLI `IntegrationCmd` / UI `LifecycleOp` + `render_integrations`.
- Decision: `stop` alone is asymmetric. `down` = `compose down` (removes the
  container); the true counterpart to a soft suspend is `stop`/`start`
  (`compose stop`/`start`), which keep the container + live session. Shipped the
  pair, not just `stop`.
- Wrote backend first (`docker.rs`, `integration.rs`, `engine.rs`) — purely
  additive, mirroring `down`/`up`.
- Mid-task: working tree (clean at start) showed concurrent edits to
  `app.rs`/`state.rs`/`main.rs` from task 2026-003 (remove docker sidecar
  surface), which renamed `DockerOp` -> `LifecycleOp` and was briefly
  non-compiling. Observed `app.rs` change between two reads -> confirmed a live
  concurrent agent. Paused UI/CLI edits and asked the user; they said "wait".
- After 2026-003 landed, re-synced: backend edits survived; `LifecycleOp` is the
  new name. Implemented the remaining UI/CLI on top.
- `state.rs`: `LifecycleOp` += `Start`/`Stop` (+ `PartialEq`/`Eq` + `slug()`);
  `inflight_integrations` map (init in `new`, cleared in `select`);
  `integration_op` Start/Stop arms. Disambiguated `Down`'s status copy ("Took
  down") from `Stop` ("Suspended").
- `app.rs`: `start_integration_op` (spawn + 400ms floor, mirrors
  `start_refresh`) and `int_button` (spinner on the active op, dim+inert on the
  rest). Rewrote the `render_integrations` controls block — collapsed the
  hand-rolled buttons into `int_button` calls and added Start/Stop.
- `main.rs`: `IntegrationCmd::Stop`/`Start` + handlers.
- Hit a couple of stale rust-analyzer diagnostics (non-exhaustive match)
  captured between edits; forced clean rebuilds to confirm real state.
- Verified: `cargo check --workspace` clean, `cargo clippy -p warren-ui` clean,
  `cargo test -p warren-core integration` 5 passed.
