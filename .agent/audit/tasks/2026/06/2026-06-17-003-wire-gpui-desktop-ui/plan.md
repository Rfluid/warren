---
task_id: 2026-06-17-003-wire-gpui-desktop-ui
last_updated: 2026-06-17T17:21:54Z
---

# Plan — wire the GPUI desktop UI

## Goal
Replace the `warren-ui` text stand-in with a real **GPUI desktop app** covering the
surface the UI owns (`docs/architecture.md`, `user-flows.md`): workspace switcher,
approval queue (approve/reject/edit-draft), task list (state + trust toggle), schedules
(add/remove/tick), sensors (bind/list), sync + docker health. Thin client: all state and
policy stay in `warren-core::Engine`.

## Environment (verified 2026-06-17)
Rust 1.94 stable, Ubuntu 26.04, display present (X11 :0 + Wayland), Vulkan loader +
`libvulkan_lvp` software rasterizer, dev libs (fontconfig/freetype2/wayland/xkb/x11/xcb)
present, github reachable, 331G free → GPUI is buildable here (docs assumed it was not).

## Approach
- Pin `gpui` to Zed tag **v1.7.2** (`aa8ac4b…`) in workspace deps.
- `gpui` behind a **default `desktop` feature**; keep `text_dashboard.rs` always
  compiling as the `--no-default-features` fallback so the crate is never bricked.
- De-risk the dependency first: minimal window, background build, read the checked-out
  gpui examples to lock the exact API for this rev.
- Build the full UI against `Engine`: one reusable text-input component; sidebar
  workspace switcher + add-workspace form; panes Approvals / Tasks / Schedules / Sensors /
  Sync+Health; actions wired straight through `Engine`.
- justfile: `ui` = desktop, `ui-text` = fallback.

## Success criteria
- `cargo build -p warren-ui` (desktop) compiles; window renders the vendeai workspace
  live from the engine.
- approve/reject, task state/trust, schedule add/remove/tick, sensor bind, sync
  commit/push/pull all invoke the engine and reflect results.
- `cargo build -p warren-ui --no-default-features` still builds the text fallback.
- `cargo test --workspace` stays green; touched docs `last_verified` refreshed.

## Risks
- GPUI standalone-from-git churn (transitive patches). Mitigate: read the pinned
  checkout's Cargo.toml/examples; add `[patch]` at our workspace root only if needed.
- Long compile → background build + poll.
