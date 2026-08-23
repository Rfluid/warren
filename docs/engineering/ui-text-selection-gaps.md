---
title: "Text selection affordances — inventory and gap analysis"
status: current
version: 0.5.0
last_updated: 2026-08-23
last_verified: 2026-08-23
source_refs:
  - path: Cargo.toml
  - path: Cargo.lock
  - path: crates/warren-ui/src/app/selectable_text.rs
  - path: crates/warren-ui/src/app/text_input.rs
  - path: crates/warren-ui/src/app/text_input/edit.rs
  - path: crates/warren-ui/src/app/markdown/render.rs
  - path: docs/engineering/ui-selectable-text.md
owner: "@rfluid"
tags: [docs, ui, gpui, text, selection, crate-extraction]
---

# Text selection affordances — inventory and gap analysis

This document inventories what a user expects from selectable text (from
browsers, from native OS text views, from editors), maps each affordance to what
Warren does, and records feasibility against crates.io **GPUI 0.2.2**.

**Phase 2 landed, and phase 3 with it.** The element was pulled out of
`app.rs` into its own crate, the P0/P1 rows below were implemented, and the
crate has since been extracted again — out of the Warren workspace entirely,
into its own repository. The `Today` column reflects the current code, and the
*What is left* section at the bottom records what is not. The design write-up is
[`ui-selectable-text.md`](ui-selectable-text.md).

## Baseline: what exists now

The element lives in its own repository and is consumed from crates.io through
the `gpui-selectable-text` workspace dependency. It depends only on `gpui` and
`unicode-segmentation` — no Warren types reach it.
`crates/warren-ui/src/app/selectable_text.rs` is the Warren adapter that
picks the theme, copy policy, word rules and right-click routing, and exposes the
`sel` / `sel_ident` / `sel_styled` / `sel_linked` helpers. ~48 call sites across
12 UI modules, unchanged by the extraction.

`TextInput` was refactored onto `gpui_selectable_text::core::boundary`, so word
motion in an editable field and double-click-to-select-a-word in a read-only run
are one implementation.

## Legend

| Mark | Meaning |
|---|---|
| ✅ | implemented today |
| ⚠️ | partially implemented / behaves surprisingly |
| ❌ | missing |
| 🚫 | out of scope (no platform support in GPUI 0.2.2, or not desktop-relevant) |

Severity is "how much a user notices": **P0** everyone hits it, **P1** common,
**P2** power-user / polish.

---

## A. Pointer gestures

| # | Affordance | Reference behavior | Today | Sev | Notes / GPUI feasibility |
|---|---|---|---|---|---|
| A1 | **Double-click → select word** | Browsers, every native text view, editors | ✅ | — | `core::boundary::word_at`, driven by `MouseDownEvent::click_count`. Word rules now live in the shared core that `TextInput` also uses. |
| A2 | **Triple-click → select paragraph/block** | Browsers select the block; macOS/Cocoa selects the paragraph; editors select the line | ✅ | — | `core::boundary::line_at`: the whole run when it has no `\n` (a soft-wrapped block, matching `<p>`), one logical line when it does (matching `<pre>`). |
| A3 | **Quadruple-click → select all** | Some browsers/toolkits escalate | ✅ | — | `Granularity::from_click_count` escalates at 4+. |
| A4 | **Drag keeps the double/triple-click granularity** | Browsers: double-click then drag extends *word by word*; triple-click then drag extends *block by block* | ✅ | — | `Granularity` is stored on the `Selection` and snapped outward on every move; dragging back inside the anchored unit keeps it whole. The affordance people actually feel. |
| A5 | **Shift+click → extend from existing anchor** | Universal | ✅ | — | `modifiers.shift` routes to `Selection::extend_to`, which keeps the current granularity. Depended on C1. |
| A6 | **Mouse-down on an existing selection does not destroy it immediately** | Browsers/OS defer: press inside a selection starts a potential text-drag; the selection only collapses on release-without-drag | ❌ | P2 | Only matters as a prerequisite for A10 (drag-the-selection-out), which GPUI cannot do across processes. Downgraded. |
| A7 | **Drag near a scroll edge autoscrolls** | Universal | ✅ | — | `SelectableText::autoscroll(handle)`, opened for the main pane by `markdown_view` via `AutoscrollScope`. The per-frame tick re-arms with `Window::request_animation_frame` — `Window::refresh` is a no-op while the window is drawing, so it cannot drive a paint-phase loop. |
| A8 | **Drag past the bottom of the text selects to the end** | Universal | ✅ | — | Investigated and **retracted** (was listed as broken in v0.1.0). `TextLayout::lines` holds one `WrappedLine` per *logical* line, and `WrappedLine::len()` is that line's byte length, so the below-bounds `Err(line_start_ix.saturating_sub(1))` payload evaluates to exactly `text.len()` for both soft-wrapped and newline-separated text. `offset_at`'s `unwrap_or_else(\|e\| e)` is correct.
| A9 | **Right-click → context menu** (Copy / Copy link / Open link / Select all / Search) | Universal | ⚠️ | P2 | Half done. The silent clipboard write is gone: the crate exposes `on_context_menu` and does **nothing** without a handler, and Warren's handler copies a link URL *and* reports it on the status bar. A real menu still needs a `defer_draw` overlay — deferred to the host, since a crate-owned overlay would fight the host's z-order and theming. |
| A10 | **Drag a selection out** (to another app / another field) | Browsers, native views | ❌ | P2 | GPUI has `on_drag` + `AnyDrag`, but cross-process text DnD is not exposed. Intra-app only. |
| A11 | **Middle-click paste source** (X11/Wayland primary) | Linux | ✅ | — | `write_to_primary` on release. |
| A12 | **I-beam cursor over text, pointer over links** | Universal | ✅ | — | |
| A13 | **Link hover feedback beyond the cursor** (underline, URL tooltip / status bar) | Browsers | ❌ | P2 | `Window::set_tooltip` exists. Style runs would need a hover-time re-highlight. |
| A14 | **Long-press / touch selection handles** | Mobile, touch laptops | 🚫 | — | GPUI 0.2.2 desktop input only. |
| A15 | **Alt/Option+drag → rectangular (column) selection** | Editors (not browsers) | ❌ | P2 | Nice-to-have for a crate that also serves log/table views. |
| A16 | **Drag-select inside a clickable row must not fire the row's click** | Universal | ✅ | — | Was a real defect: `elements/div.rs:2157-2160` only cancels the pending click when a `drag_listener` is registered, and Warren's rows use bare `.on_click`. Fixed by tracking the press position and calling `cx.stop_propagation()` on a drag-ending mouse-up — our listener runs before the ancestor's in the bubble phase. |

## B. Keyboard

The root blocker for this whole section: `SelectableText` has **no focus
handle** by design, and GPUI dispatches key events along the *focus path*
only. Two viable designs, both crate-level decisions:

1. **Focusable-on-selection** — take a focus handle and focus it when a
   selection starts (Zed's markdown does roughly this). Cost: focus stealing,
   the exact thing the current design avoids.
2. **Global-action bridge** — the host registers window-root handlers for
   `Copy` / `SelectAll` / `Cancel`; the handler asks the crate's global
   registry which selection is active and acts on it. No focus, no caret.
   Covers B1/B2/B5 but *not* the arrow-key motions (B3/B4), which need real
   key focus.

**Shipped: (2), and it turned out to cover more than expected.** The rows below
that this section called "needs focus" (B3/B4) do not:
`observe_keystrokes` handles `shift`+arrow exactly as well as `Ctrl+C`. Option (1)
was never needed.

`keyboard::register_keyboard_bridge` — but as an
`App::observe_keystrokes` observer, *not* a keybinding. A context-free
`KeyBinding` would have been actively harmful: `Keymap::binding_enabled` scores a
binding with no context predicate as `Some(contexts.len())`, the **maximum**
depth, so a context-free `ctrl-c` ties with `TextInput`'s own and ties break on
registration order. The observer fires only when `KeystrokeEvent::action` is
`None`, so it can never shadow anything.

The remaining seam — a focused `TextInput` with an empty selection winning the
keymap — is handled by `TextInput::copy` falling through to
`copy_active_selection`.

Unmodified arrow keys are left unclaimed: there is no caret to move, so they stay
available to the host.

| # | Affordance | Reference | Today | Sev | Notes |
|---|---|---|---|---|---|
| B1 | **Ctrl/Cmd+C copies the selection** | Universal | ✅ | — | Via the keystroke observer, routed through the owning run's `on_copy` hook so a host veto applies here too. |
| B2 | **Ctrl/Cmd+A selects all** | Universal | ✅ | — | Scoped to the run last touched, since there is no cross-run document (C2). |
| B3 | **Shift+Arrow / Shift+Ctrl+Arrow extends by char / word** | Universal | ✅ | — | **The "needs real key focus" claim was wrong** — the same keystroke observer that carries `Ctrl+C` carries `shift`+arrow, for the same reason: nothing else claimed the key. `SelectionMotion` + `Selection::set_head`, which pins the tail, collapses the anchor to a point and drops to character granularity (so `shift`+`→` after a double-click moves one char, as in browsers). |
| B4 | **Shift+Home/End, Ctrl+Shift+Home/End, Shift+Up/Down** | Universal | ✅ | — | Line edges from `boundary::line_at`; run edges are trivial; row motion needs the painted `TextLayout`, which the run state now keeps. The head is scrolled back into view after each step (`motion::reveal`). PageUp/Down not bound — no viewport-page concept for a single run. |
| B5 | **Escape clears the selection** | Universal | ✅ | — | Same observer, only when no action claimed the key. |
| B6 | **Ctrl+F find-in-page: highlight all matches, Enter cycles** | Browsers | ❌ | P2 | Needs a public "extra highlight ranges" API on the element — worth designing into the crate even if the host implements the UI. |
| B7 | **Tab reaches the text region** | Browsers (links), caret browsing | 🚫/❌ | P2 | Deliberately out of scope for read-only prose; links arguably should be tab-reachable. |
| B8 | **Caret browsing (F7)** | Firefox | 🚫 | — | Not worth it. |

## C. Selection model

| # | Affordance | Reference | Today | Sev | Notes |
|---|---|---|---|---|---|
| C1 | **Directional selection (anchor + head, not min..max)** | Universal | ✅ | — | `core::Selection { anchor: Range, head: usize, granularity }`. The anchor is a *range*, not a point, which is what keeps a double-clicked word whole while dragging back into it. Unblocked A5. |
| C2 | **Cross-element / cross-block selection** | Browsers select straight across paragraphs, headings, list items | ❌ | **P0** for markdown | Documented as a known limitation. Each markdown block is its own `sel` run with its own `TextLayout`; a drag is clipped to one run. Needs a host-level "selection document": ordered registration of participating runs + a global anchor/head expressed as `(run_key, offset)`. This is the single largest piece of work in the list, and the one that most distinguishes a real crate from the current element. |
| C3 | **Multi-range selection** (Ctrl+click adds a range) | Firefox; editors | ❌ | P2 | `SmallVec<[Range; 1]>` instead of one range. Cheap to design in now, expensive to retrofit. |
| C4 | **Grapheme-cluster correctness** (emoji, ZWJ sequences, combining marks) | Universal | ✅ | — | `unicode-segmentation` (already in the lock via GPUI). Every offset the core returns is snapped to a cluster boundary, and `TextInput` was refactored onto it — its `char`-wise stepping used to split family emoji. |
| C5 | **UAX#29 word segmentation** (CJK, Thai, no-space scripts) | Browsers via ICU | ❌ | P2 | `char_kind` (alnum/`_` = word) is a Latin approximation. `unicode-segmentation` gets most of the way; real CJK needs a dictionary. Document the limit. |
| C6 | **Bidi / RTL selection** | Browsers select the *visual* run correctly for logical ranges | ❌ | P2 | A logical range in mixed-direction text is visually discontiguous; one quad per row is wrong there. GPUI's `WrappedLine` shaping does handle bidi, so `position_for_index` is usable — the quad builder is what needs per-run splitting. |
| C7 | **Selection survives content change** | Browsers reset; editors re-anchor | ✅ | — | Was a real panic risk: `text[sel]` guarded only by `sel.end <= text.len()` could slice mid-UTF-8 after a re-render swapped the text under the same `ElementId`. `paint` now diffs the text and calls `Selection::revalidate`, which snaps both ends to cluster boundaries and drops the selection if it cannot be salvaged. Covered by two unit tests. |
| C8 | **Selection dims when the window loses focus** | Browsers, macOS, Windows | ✅ | — | `Window::is_window_active` picks `SelectionStyle::background_inactive`. |

## D. Copy semantics

| # | Affordance | Reference | Today | Sev | Notes |
|---|---|---|---|---|---|
| D1 | **Soft wraps do not become newlines** | Universal | ✅ | — | We slice the source string, not `wrapped_text()`. Correct by construction. |
| D2 | **Copy-on-release stomps the clipboard** | No browser or OS does this | ✅ | — | Now a `CopyPolicy`, and Warren picked `CommandOnly`: selecting text no longer touches the clipboard. Primary-selection-on-drag-end stays (that *is* the X11/Wayland convention, and it is a separate buffer). **Behavior change** — see `ui-selectable-text.md`. |
| D3 | **Two clipboard flavors (`text/plain` + `text/html`)** | Browsers | 🚫 | — | `ClipboardItem` in GPUI 0.2.2 is string/image; no MIME negotiation. Note it as a platform limit. |
| D4 | **Copying styled/markdown content reconstructs structure** (list bullets, code fences, heading marks) | Browsers paste rich text; editors copy source | ❌ | P1 | `markdown/render.rs` flattens each block to plain text for the layout, so copying a list yields the items with no bullets. The crate needs a "copy text ≠ layout text" mapping — a per-run `copy_source: Option<SharedString>` plus an offset map. |
| D5 | **Multi-block copy joins with blank lines** | Browsers | ❌ | P1 | Blocked on C2. |
| D6 | **Copy trims the trailing partial-glyph selection sanely** | Universal | ✅ | — | |

## E. Visual / theming / a11y

| # | Affordance | Reference | Today | Sev | Notes |
|---|---|---|---|---|---|
| E1 | **Themable selection color** | Every toolkit | ✅ | — | `SelectionStyle` (active bg, inactive bg, corner radius, both cursors), resolved per element: explicit `.style(..)` → app-global `SelectionTheme` → default. |
| E2 | **Selected-text foreground override** | Windows/high-contrast, many themes | 🚫 | — | **Not implementable on GPUI 0.2.2.** Recoloring means new `TextRun`s, which are built in `request_layout` — and `Window::with_element_state` asserts paint-or-prepaint, so an element cannot know its own selection there. No dead knob was shipped. Silver lining: quad-only highlighting means extending a selection never re-shapes the text. |
| E3 | **Highlight geometry with mixed line heights in one run** | Browsers | ✅ n/a | — | Investigated and **retracted** (was listed as broken in v0.1.0). GPUI 0.2.2 keeps a *single* `line_height` per `TextLayout` (`TextLayoutInner.line_height`), and `position_for_index` advances y in exact multiples of it, so `((end.y - start.y) / line_height).round()` is exact. Mixed font sizes inside one `StyledText` change glyph size, not line height. Would only break if GPUI gained per-run line heights.
| E4 | **Middle-row quads span the text, not the element box** | Browsers fill to the line-box edge | ✅ | P2 | Re-examined: filling middle rows `bounds.left()..bounds.right()` **is** the browser behavior. Only mis-reads for centered/right-aligned or heavily padded runs, which we do not render.
| E5 | **Wrap-boundary index is unambiguous** | Universal | ⚠️ | P2 | An offset exactly at a soft-wrap point can resolve to end-of-previous-row or start-of-next; expect an occasional stray row-wide quad. Needs an explicit affinity (upstream/downstream) in the model. |
| E6 | **Rounded selection ends / corner joins** | Zed, macOS | ❌ | P2 | Pure cosmetics; make it a style token. |
| E7 | **Screen-reader exposes the text and the selection** | Browsers via AX APIs | 🚫 | — | GPUI 0.2.2 exposes no accessibility tree we can populate. Record as a known limit. |
| E8 | **Empty-run / zero-height edge cases** | — | ✅ | — | `selection_quads` bails on an empty range, a `None` from `position_for_index`, and a non-positive `line_height`, and clamps each quad's right edge above its left. |

## F. Engineering / integration

| # | Item | Today | Sev | Notes |
|---|---|---|---|---|
| F1 | **One live selection per scope** | ✅ | — | The `Weak`-keyed scope registry carried over unchanged, and now also holds the most-recent run so the keyboard bridge has something to act on. The stale limitation note in `ui-selectable-text.md` is corrected. |
| F2 | **Click anywhere clears** | ✅ | — | Every run registers a global mouse-down listener to self-clear. |
| F3 | **Per-frame cost** | ✅ | — | The link probe is gated on `hitbox.is_hovered`, so it is one hit-test per frame total instead of one per run. The three mouse listeners per run stay (they early-out on `dragging` / hover) — they have to be registered every frame to catch events between a press and the next paint. |
| F4 | **No public event hooks** | ✅ | — | `on_selection_change`, `on_click`, `on_double_click`, `on_link_click`, `on_context_menu`, `on_copy` (rewrite or veto). The `on_copy` hook is stored on the run state, not just the element, so a `Ctrl+C` through the bridge honors it too. |
| F5 | **Word/boundary logic duplicated** | ✅ | — | `core::boundary` is the single implementation; `TextInput`'s four boundary helpers now delegate to it, and its local `CharKind` / `char_kind` are gone. |
| F6 | **Test coverage** | ✅ | — | 37 unit tests over classification, grapheme stepping, word/line spans, granularity escalation, the anchor/head algebra, keyboard extension (including "mouse-select then shift+arrow"), and the stale-offset cases. No window required. |
| F7 | **Grep-enforced funnel** | ✅ | — | `scripts/check-selectable-text.sh` now bans `StyledText`/`InteractiveText` anywhere in warren-ui and `SelectableText::new` outside the adapter, skipping comment-only lines. |

---

## Defects found, and what happened to them

Fixed:

1. **A16** — drag-selecting inside a clickable row also activated the row. GPUI's
   drag-cancel is gated on a registered `drag_listener`, which Warren's rows do
   not have. Fixed with `cx.stop_propagation()` on a drag-ending mouse-up. The
   contradicting claim in `ui-selectable-text.md` is corrected there.
2. **C7** — a byte range retained across a content change could slice at a
   non-UTF-8 boundary (`text[sel]`) and panic. Fixed by re-validating against the
   new text every paint.
3. **A9** — right-click on a link silently overwrote the clipboard. The element
   now does nothing without a handler; Warren's handler copies *and* reports on
   the status bar.

Retracted after reading GPUI's text system — both were misreadings, not bugs:

4. **A8** (below-bounds offset) — `TextLayout::lines` is one `WrappedLine` per
   *logical* line, so the `Err` payload works out to exactly `text.len()`.
5. **E3** (mixed line heights) — GPUI keeps one `line_height` per `TextLayout`,
   so the row-count division is exact.

Found while verifying, unrelated to selection but blocking every debug-build
launch:

6. **`.hover(..)` applied twice to the same div** (`icon_plain` in `widgets.rs`,
   then again at its `shell.rs` call site) tripped GPUI's
   `"hover style already set"` debug assert, so `cargo run` panicked on the first
   sidebar render. Release builds skip the assert and silently drop the first
   hover style. Confirmed pre-existing on `HEAD` in a clean worktree before
   touching it; both refinements are now merged into one closure.

## What is left

Ordered by user-visible payoff:

1. **C2 — cross-run selection.** The one remaining P0-class gap. A drag from one
   markdown block into the next selects only the first, so copying a whole
   document takes one gesture per block. Needs a "selection document": ordered
   registration of participating runs plus a global anchor/head expressed as
   `(run_key, offset)`. Deserves its own design pass; the `Selection` model and
   the scope registry were built to be extended into it.
2. **D4 / D5 — markdown copy fidelity.** Copying a list yields the items with no
   bullets, because blocks are flattened to plain text for the layout. The
   element accepts a `copy_source`, but honors it only for a whole-run selection
   (there is no offset map). Doing it properly means the renderer emitting a
   rendered↔source offset map alongside each block.
3. **A9 — a real context menu.** The callback and the payload exist; the overlay
   does not. Host-side work.
4. **A6 + A10 — press-on-selection defers, drag the selection out.** Only
   worthwhile together, and GPUI 0.2.2 has no cross-process text drag.
5. **C3 — multi-range selection**, **C5 — UAX #29 segmentation for CJK**,
   **C6 — bidi-aware quads**, **A13 — link tooltips**, **A15 — column select**,
   **E6 — rounded highlight ends** (the style token exists, unused). All P2.

Blocked on GPUI, recorded so nobody re-litigates them: **E2** (selected-glyph
recoloring), **E7** (accessibility tree), **D3** (`text/html` clipboard flavor),
**A14** (touch selection handles).

## Crate shape as built

```text
gpui-selectable-text 0.1.0      published crate — source in its own repository
  core/          no GPUI: CharClassifier/CharKind, grapheme + word + line
                 boundaries, Granularity, the {anchor, head} Selection algebra.
                 37 unit tests, no window.
  motion.rs      SelectionMotion (shift+arrow targets) + scroll-to-reveal.
                 Needs a TextLayout, hence outside core.
  style.rs       SelectionStyle { background, background_inactive,
                 corner_radius, cursor, link_cursor } + the SelectionTheme global.
  registry.rs    SelectionScope, the Weak scope→owner map, the most-recent run,
                 and the public copy / clear / select-all entry points.
  events.rs      CopyPolicy, CopyTrigger, and the handler bundle.
  keyboard.rs    the focus-free keystroke-observer bridge (copy / select-all /
                 clear / shift+arrow extension).
  element.rs     the GPUI Element: gestures → core, core → quads.
```

Deviations from the phase-1 sketch, all forced by GPUI:

- No `document.rs` yet — cross-run selection (C2) is still open.
- No selected-glyph foreground in `style.rs` (E2 is not implementable).
- The keyboard bridge is a keystroke *observer*, not the "global-action bridge"
  the sketch assumed; a context-free keybinding would have shadowed the host's
  text-field `Ctrl+C` non-deterministically.

The crate also carries `README.md` (the public surface and the known limits,
written for someone who has never seen Warren) and `CONTRIBUTING.md` (which
records the four decisions that read as bugs and are not, so a future
contributor does not "fix" one). Its own CI runs fmt / clippy / tests /
`cargo publish --dry-run` on Linux, macOS and Windows, plus cargo-audit, CodeQL,
SBOM and gitleaks.

The rows below are still tracked here rather than in the crate's issue tracker:
this inventory is what justified the design, and Warren is the only consumer so
far. Move it once that stops being true.

## Related

- [`ui-selectable-text.md`](ui-selectable-text.md) — the design write-up and the
  funnel rule (both corrections applied).
- `crates/warren-ui/src/app/text_input/edit.rs` — the boundary logic to lift.
- Zed: `crates/markdown/src/markdown.rs` (cross-block selection reference),
  `crates/editor/src/movement.rs` (granularity + word motion reference).
