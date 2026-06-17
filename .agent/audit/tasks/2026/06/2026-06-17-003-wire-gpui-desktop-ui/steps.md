---
task_id: 2026-06-17-003-wire-gpui-desktop-ui
---

# Steps

- Read the whole project: `Engine` API boundary, `warren-types`, the 10 user-flows,
  architecture. UI must cover: workspace switcher, approvals (approve/reject/edit-draft),
  tasks (state + trust), schedules (add/remove/tick), sensors, sync + docker health.
- Probed env: Rust 1.94, Ubuntu 26.04, display present, Vulkan loader + `lvp` software
  rasterizer, fontconfig/freetype/wayland/xkb/x11/xcb dev libs, github reachable. GPUI is
  buildable here (the docs' "no GPU stack" assumption is stale).
- **Dead end:** first pinned `gpui` to Zed git rev v1.7.2 and started a build → cloning
  the whole Zed monorepo is huge and rust-analyzer's `cargo metadata` kept grabbing the
  package-cache lock, starving the build.
- **Pivot (user pointer):** `~/development/Rust/aura/kernel/vendor/gpui` shows gpui ships
  to crates.io as `gpui = "0.2.2"` (edition 2024). Published crates can't have git/path
  deps, so `gpui = "0.2.2"` resolves cleanly with NO Zed clone and NO patches (aura only
  vendors it for a macOS-26 fix, irrelevant on Linux). Switched the dep.
- Locked the exact 0.2.2 API by reading the vendored examples (`hello_world`, `uniform_list`,
  `input` for the text field) + grepping the source (ElementId conversions, FontWeight,
  overflow-scroll).
- Crate structure: `gpui` behind default `desktop` feature; `text_dashboard.rs` is the
  `--no-default-features` fallback so the crate is never bricked.
- Wrote: `app/state.rs` (engine owner + all actions, GPUI-free), `app/theme.rs`,
  `app/format.rs`, `app/text_input.rs` (reusable single-line input adapted from gpui's
  example, char-boundary nav so no extra crate), `app.rs` (root view, sidebar switcher,
  tabbed panes, status bar).
- **Lock contention:** rust-analyzer's two hung `cargo metadata` PIDs held the package-cache
  lock all session; killed them by PID, then launched a clean build that got past
  resolution ("Updating crates.io index") and is compiling gpui + the UI.
- justfile: `ui` = desktop app, `ui-text` = fallback.
