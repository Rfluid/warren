---
task_id: 2026-06-17-002-implement-warren-core-engine-cli
---

# Steps

- Read all of `docs/` + `.agent/context` + memory. Locked onto the 5 invariants
  and the two-class trust model as the spine of the design.
- **Decision:** machine-local registry (`$WARREN_HOME/registry.json`) separate
  from per-workspace SQLite (`<repo>/.warren/state.db`). Registry is machine
  state (not git-synced); workspace durable state is git-synced as text.
- **Decision:** shell out to the `git` CLI for sync (no libgit2) — fewer deps,
  matches the human's own conflict-resolution workflow (D3).
- **Decision:** no `uuid`/`rand`/`chrono` deps — hand-rolled `new_id` (nanos +
  atomic counter, base36) and UTC-seconds timestamps; `DailyAt` computed via
  `rem_euclid(86400)` so no date library is needed.
- **Invariant enforcement:** `approval::decide` clamps any outward `*.send` to
  `RequireHuman` *before* consulting policy, so a misconfigured `Auto` rule
  cannot relax it. Covered by `outward_never_auto_even_if_policy_says_auto`.
- **Dead end:** `rusqlite 0.40` pulled `libsqlite3-sys 0.38.1`, which uses the
  unstable `cfg_select!` macro → won't build on stable rustc 1.94. Fixed by
  pinning `rusqlite = "0.37"` + `libsqlite3-sys = "=0.35.0"`.
- Built core (10 tests green), then the clap CLI, then made `warren-ui` a text
  dashboard over the same `Engine` API (GPUI can't build offline w/o a pinned
  Zed rev + GPU stack).
- Ran an end-to-end CLI smoke test in temp dirs: workspace add → sensor bind →
  task → internal auto-fire → outward gate → edit+approve → outbox → schedule →
  tick → git log. All green. `cargo clippy --workspace --all-targets` clean.
