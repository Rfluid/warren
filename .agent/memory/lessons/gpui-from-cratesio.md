---
id: gpui-from-cratesio
type: lesson
title: Depend on GPUI via crates.io (gpui = "0.2.2"), not a Zed git rev
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
discovered: 2026-06-17
source_task: 2026-06-17-003-wire-gpui-desktop-ui
source_refs:
  - path: Cargo.toml
  - path: crates/warren-ui/Cargo.toml
owner: "@rfluid"
confidence: high
tags: [rust, dependencies, gpui, ui, build]
---

# Depend on GPUI via crates.io (gpui = "0.2.2"), not a Zed git rev

## What
GPUI ships to crates.io as the `gpui` crate (0.2.x, **edition 2024** → needs
rustc ≥ 1.85; we build on 1.94). Use `gpui = "0.2.2"` in `[workspace.dependencies]`.
Because crates.io forbids git/path deps in published crates, this resolves with a
**self-contained dependency tree — no Zed monorepo clone and no transitive
`[patch]` entries**. In `warren-ui` it sits behind a default `desktop` feature
(`gpui = { workspace = true, optional = true }`); the text dashboard is the
`--no-default-features` fallback.

## Why it matters
The obvious-looking path — `gpui = { git = "https://github.com/zed-industries/zed",
rev = "…" }` — is a trap: it clones Zed's entire history (hundreds of MB, minutes),
and gpui's transitive deps there rely on Zed's workspace `[patch]` table that does
**not** apply to downstream consumers, so builds break in confusing ways. The
crates.io crate is the same code (aura vendors it only to apply a macOS-26 fix that
is irrelevant on Linux) without any of that pain.

## How to apply
- Pin `gpui = "0.2.x"` at the workspace root; keep it optional behind a UI feature.
- The exact 0.2.2 API (Render/Window/Context, `cx.open_window`, `cx.listener`, the
  custom-`Element` + `EntityInputHandler` text-input pattern) is readable in the
  vendored examples at `~/development/Rust/aura/kernel/vendor/gpui/examples`
  (`hello_world.rs`, `uniform_list.rs`, `input.rs`) — read those before guessing.
- Build is the long pole (gpui pulls blade-graphics/cosmic-text/wayland/font-kit).
  rust-analyzer's `cargo metadata` holds the global `~/.cargo/.package-cache` lock
  and can starve a manual build during resolution; if a build sits on "Blocking
  waiting for file lock", kill the hung `cargo metadata` PIDs. Related: [[architecture-invariants]].
