---
task_id: 2026-06-20-002-gpui-read-only-selectable-copyable-text-element
---

# Steps

1. Researched Zed: selection lives in `markdown.rs` painted over a `RenderedText`
   (mouse-down anchor / move extend / up copy + primary clipboard), and GPUI's
   `InteractiveText` wraps `StyledText` and keeps interaction state in
   `with_element_state`. Confirmed GPUI ships no generic selectable element.
2. Decision: don't hand-roll wrap/height math (the hard part — `request_layout`
   runs before bounds are known). Wrap `StyledText`, which solves layout via
   `request_measured_layout` and exposes a `TextLayout` with
   `index_for_position` / `position_for_index` / `bounds` / `line_height`.
3. Verified the needed APIs exist in the pinned gpui 0.2.2: `with_element_state`,
   `with_optional_element_state`, `insert_hitbox` + `Hitbox::is_hovered`,
   `set_cursor_style`, `on_mouse_event`, `write_to_primary`/`write_to_clipboard`,
   `fill`, and the `elements::*`/`window::*` re-exports at the crate root.
4. Wrote `app/selectable_text.rs`: `SelectableText` element + `SelectionState`
   (`Rc<Cell/RefCell>` cells) + `sel` helper. Delegates request_layout/prepaint/
   glyph-paint to `StyledText`; adds highlight quads, drag handlers, copy-on-release.
5. Wired into `app.rs`: `mod`/`use`, added `sel_muted`/`sel_faint` beside
   `muted`/`faint`, converted approval reason/source/summary + draft display,
   task detail, and the agent id·kind·command line.
6. Enforcement: `scripts/check-selectable-text.sh` (funnel rule — no raw
   `StyledText`/`InteractiveText` outside the module). Wired into
   `quality-and-security.yml` and `pre-pr.sh` (wave 1, gates wave 2).
7. Doc: `docs/engineering/ui-selectable-text.md` + index row in `docs/README.md`.
8. Green: `cargo fmt`, `cargo clippy --all-targets -D warnings`, `cargo test`
   (33 passed), guard passes, `bash -n pre-pr.sh` ok.

## Not done / caveats
- Could not visually verify selection in this headless env (GPUI needs a
  display). Logic-checked against empty/edge inputs (guards on empty range and
  `start < end <= len`).
