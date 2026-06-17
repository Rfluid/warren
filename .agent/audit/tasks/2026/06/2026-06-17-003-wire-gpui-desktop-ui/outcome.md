---
task_id: 2026-06-17-003-wire-gpui-desktop-ui
result: success
ended: 2026-06-17
---

# Outcome

## Result
Shipped. `warren-ui` is now a real GPUI desktop app. `cargo build -p warren-ui`
compiles with **0 warnings**, `cargo clippy -p warren-ui` is clean (the repo's
`-D warnings` gate), the binary launches and holds a window open (Vulkan context +
event loop, no panic), and `cargo build -p warren-ui --no-default-features` still
builds the text fallback.

## What shipped
- `gpui = "0.2.2"` (crates.io) behind a default `desktop` feature; text dashboard
  preserved as the `--no-default-features` fallback (`text_dashboard.rs`).
- `app/state.rs` — GPUI-free engine owner + every UI action (approvals incl. draft
  edit, tasks state/trust, schedules add/remove/tick, sensors, sync, docker,
  workspace add/remove, ad-hoc agent run).
- `app/text_input.rs` — reusable single-line input (adapted from gpui's `input`
  example; char-boundary nav, click-to-focus, copy/paste).
- `app.rs` — root view: workspace switcher sidebar + add form, tabbed panes
  (Approvals / Tasks / Schedules / Sensors / Sync & Health), status bar.
- `app/theme.rs`, `app/format.rs`; justfile `ui` (desktop) + `ui-text` (fallback);
  roadmap Step 5 → ✅.

## What was learned
- **GPUI is a published crate.** `gpui = "0.2.2"` resolves from crates.io with no Zed
  monorepo clone and no transitive git patches (published crates can't have git/path
  deps). The Zed-git-rev path is a trap — huge clone, lock contention. See memory
  `lessons/gpui-from-cratesio`.
- gpui 0.2.2 is **edition 2024** (needs rustc ≥ 1.85; we're on 1.94).
- rust-analyzer's `cargo metadata` holds the global `~/.cargo/.package-cache` lock and
  can starve a CLI build during dep resolution; killing the hung metadata PIDs unblocks it.

## Follow-ups
- Live approval refresh (currently reloads on action; no background poll). The F8 sync
  cadence (auto-commit/push/pull timers) is not wired into the UI yet.
- Window-close should quit the process (only ctrl-q is bound today).
- Verify on a headless host that `--no-default-features` is the right fallback path.
