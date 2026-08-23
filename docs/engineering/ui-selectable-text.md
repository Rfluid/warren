---
title: "Warren — read-only selectable text (GPUI)"
status: current
version: 0.5.0
last_updated: 2026-08-23
last_verified: 2026-08-23
source_refs:
  - path: Cargo.toml
  - path: Cargo.lock
  - path: crates/warren-ui/src/app/selectable_text.rs
  - path: crates/warren-ui/src/app/text_input.rs
  - path: scripts/check-selectable-text.sh
owner: "@rfluid"
tags: [docs, ui, gpui, text]
---

# Read-only selectable text

> **Status: implemented, extracted, and published.** Warren consumes
> `gpui-selectable-text` from crates.io through the dependency declared once in
> the workspace root `Cargo.toml`; no sibling checkout is required. warren-ui
> reaches it only through the thin adapter at
> `crates/warren-ui/src/app/selectable_text.rs`. The funnel rule is
> grep-enforced by `scripts/check-selectable-text.sh` (CI + `pre-pr.sh`).
>
> Gap analysis that drove this: [`ui-text-selection-gaps.md`](ui-text-selection-gaps.md).

## The problem

In GPUI a plain `div().child("…")` renders its string through the framework's
internal `StyledText`, but hides the `TextLayout`. With no layout handle there is
no hit-testing, so the user **cannot select or copy** the text. Warren shows a
lot of agent-provided content this way (approval reasons, task details, agent
ids and commands, feed bodies), and none of it was copyable.

The naive fix — wrap the text in the editable `TextInput` — is wrong: it turns a
label into a **focusable, IME-driven input** with a caret and focus stealing, and
forces the **call site to restructure** (`div` child → a stored
`Entity<TextInput>`, one per dynamic list row).

Zed solves this in `crates/markdown/src/markdown.rs` by painting a selection
highlight and running mouse handlers on top of a laid-out read-only
`RenderedText`; GPUI's own `InteractiveText` uses the same shape. Warren does the
same, built only on the primitives crates.io GPUI 0.2.2 ships.

## Architecture

```text
gpui-selectable-text 0.1.0 (crates.io) host-agnostic; depends only on gpui
  core/       GPUI-free &str math — grapheme + word boundaries, Granularity,
              the Selection anchor/head model. 37 unit tests, no window needed.
  motion.rs   SelectionMotion (the shift+arrow targets) and scroll-to-reveal.
              Outside core because row motion needs a laid-out TextLayout.
  style.rs    SelectionStyle + the app-global SelectionTheme.
  registry.rs SelectionScope, the scope→owner map, and the public
              copy / clear / select-all / extend entry points.
  events.rs   on_selection_change / on_click / on_double_click / on_link_click /
              on_context_menu / on_copy (vetoable), and CopyPolicy.
  keyboard.rs the focus-free Ctrl+C / Ctrl+A / Escape / shift+arrow bridge.
  element.rs  the GPUI Element that wires it together.

crates/warren-ui/src/app/selectable_text.rs    Warren's adapter
  install()   selection theme (theme::ACCENT @ 20% alpha) + keyboard bridge
  sel / sel_ident / sel_styled / sel_linked     the call-site helpers
  AutoscrollScope                               drag-autoscroll for a pane
  Notice                                        right-click feedback → status bar
```

The split is the point: **nothing above the adapter line knows Warren exists.**
The crate depends on `gpui` and `unicode-segmentation`, nothing else, which is
what made the extraction a move rather than a rewrite. Everything
Warren-specific — the accent tint, `CopyPolicy::CommandOnly`, identifier word
rules, right-click-to-status-bar, the pane autoscroll scope — is supplied by the
adapter at construction time.

### Working across the two repos

Changes that alter the element's behavior belong in the crate's own PR (its CI
runs fmt / clippy / tests / packaging on Linux, macOS and Windows). Publish a
compatible crate release before updating Warren's workspace dependency, then
run Warren's `pre-pr.sh` to verify the integration.

`TextInput` was refactored onto `gpui_selectable_text::core::boundary`, so word
motion in an editable field and double-click-to-select-a-word in a read-only run
are now literally the same code. That also fixed a latent bug: the old
`previous_boundary` / `next_boundary` stepped by `char`, which splits
multi-codepoint emoji and combining-mark sequences. The core steps by grapheme
cluster.

## What the user gets

| Gesture / key | Behavior |
|---|---|
| drag | select by grapheme cluster |
| double-click | select the word — and a drag after it extends **word by word** |
| triple-click | select the logical line (the whole run when it has no `\n`) |
| quadruple-click | select the run |
| `shift`+click | extend from the existing anchor, in the current granularity |
| drag to a pane edge | autoscroll (where an `AutoscrollScope` is open) |
| `shift`+`←`/`→` | extend by one grapheme cluster |
| `ctrl`+`shift`+`←`/`→` (`alt` on macOS) | extend by one word |
| `shift`+`↑`/`↓` | extend by one visual row |
| `shift`+`Home`/`End` | extend to the line edge |
| `ctrl`+`shift`+`Home`/`End` | extend to the run edge |
| `Ctrl`/`Cmd`+`C` | copy the selection |
| `Ctrl`/`Cmd`+`A` | select the whole run you last touched |
| `Escape` | clear |
| click elsewhere | clear |
| right-click a link | copy its URL **and say so** on the status bar |
| hover | I-beam, or a pointing hand over a link |

Only one run holds a selection at a time (per `SelectionScope`); the highlight
dims while the window is inactive.

### The selection model, and why it is not a `Range`

State is `anchor: Range<usize>` + `head: usize` + `Granularity`, not a normalized
`min..max`. Two things a single range cannot express:

1. **Direction.** `shift`+click has to know which end is pinned.
2. **A granular anchor.** After a double-click the anchored *word* must stay whole
   even when the pointer drags back into the middle of it, and the far edge must
   snap outward to whole words.

The sticky granularity is the part that makes the gesture feel right. Browsers do
not merely select a word on double-click; they remember that the selection *is*
word-granular. Without that, double-click-then-drag degrades to a character
selection on the first pixel of movement and the gesture reads as broken.

### Why the keyboard bridge is an observer, not a keybinding

`SelectableText` is deliberately unfocusable — that is the whole point, and a
focus handle would make every label a focus target with a caret. But GPUI
dispatches key events along the **focus path**, so an unfocused element can never
receive `Ctrl+C`.

The obvious workaround is worse than it looks. `Keymap::binding_enabled` scores a
binding with *no* context predicate as `Some(contexts.len())` — the **maximum**
depth — so a context-free `ctrl-c` ties with (or beats) `TextInput`'s own
`ctrl-c`, and ties break on registration order. A crate whose copy shortcut
shadows the host's text field depending on which `bind_keys` ran first is not
shippable.

So the bridge listens through `App::observe_keystrokes`, which fires *after* the
whole action pipeline has resolved, and acts only when `KeystrokeEvent::action`
is `None` — i.e. when nothing else claimed the key. A focused `TextInput` keeps
its `Ctrl+C`; with nothing focused, the read-only selection gets it. Nothing is
shadowed.

One seam remains, handled explicitly: a focused `TextInput` with an *empty*
selection wins the keymap even though the user's real selection is elsewhere.
`TextInput::copy` therefore falls through to
`gpui_selectable_text::copy_active_selection` when it has nothing of its own.

The same observer carries `shift`+arrow. An earlier version of this doc claimed
arrow-key selection motion "needs real key focus" — **that was wrong**, and it is
the reason the feature was initially skipped. Nothing about `shift`+`→` is
different in kind from `Ctrl`+`C`: both are keystrokes nothing else claimed, and
both resolve against the run the registry last saw. The modifier layout mirrors
`TextInput`'s bindings on each platform (word-wise on `ctrl`, or `alt` on macOS;
line-wise on `Home`/`End` or `cmd`+`←`/`→`; run-wise on `ctrl`+`Home`/`End` or
`cmd`+`↑`/`↓`), so an editable field and a read-only run behave the same.

**Unmodified** arrow keys are deliberately left alone: there is no caret to move,
so they stay available to the host for scrolling and list navigation.

### Keyboard extension hands control to the caret

`shift`+arrow does **not** reuse the mouse's `extend_to`. After a double-click,
`shift`+`→` grows the selection by one *character*, not one word — browsers
behave the same way, because the click granularity governs the gesture that
created the selection, not everything that follows.

`Selection::set_head` implements that: it pins the current `tail`, collapses the
anchor from a range to a point, and drops to `Granularity::Character`. Collapsing
the anchor is what lets `shift`+`←` eat back *into* the word you double-clicked —
something a drag deliberately cannot do, because a drag keeps the anchored unit
whole.

Row-wise motion (`shift`+`↑`/`↓`) lives in `motion.rs` rather than `core`,
because "one visual row" only exists against a laid-out `TextLayout`: a
soft-wrapped paragraph has rows the string knows nothing about. The run state
keeps the last painted layout for exactly this. The head is also scrolled back
into view after each extension (`motion::reveal`) wherever the host supplied a
`ScrollHandle` — without that, `shift`+`↓` grows a selection the user cannot
see.

### Copy policy — a behavior change

Warren now uses `CopyPolicy::CommandOnly`. **Selecting text no longer writes the
clipboard**; `Ctrl`/`Cmd`+`C` does.

The old copy-on-release existed because with no focus handle there was no way to
receive `Ctrl+C` at all, so a drag was the only copy gesture available. The
bridge removed that constraint, and no browser or desktop text view overwrites
the clipboard just because you selected something.

On Linux the *primary* selection is still written on drag end, so middle-click
paste keeps working — a separate buffer that cannot clobber a `Ctrl+C`.

### Theming

`SelectionStyle` carries the active and inactive highlight colors, corner radius,
and both cursors. `install()` sets the app-global default from
`theme::ACCENT`-at-20%; a single run can override with `.style(..)`.

One knob is deliberately absent: a **foreground override for selected glyphs**.
Recoloring text means handing different `TextRun`s to the layout, and GPUI 0.2.2
asserts paint-or-prepaint in `Window::with_element_state`, so an element cannot
know its own selection while building those runs. The highlight is always quads
behind the glyphs — which is also why extending a selection never re-shapes the
text.

### Word rules

`CharClassifier::PROSE` (alphanumeric + `_`) is the default, matching Zed's plain
buffer. `CharClassifier::IDENTIFIER` additionally treats `-`, `.`, `/`, `:` and
`@` as word characters, so a double-click on `sched-4f2a`, `~/src/warren` or
`claude --print` selects the whole token instead of one fragment between
separators. `sel_ident` (and `sel_faint` / `sel_muted_ident`, which are where ids,
paths and commands live) use it.

## Corrections to earlier versions of this doc

Two claims in v0.2.0 were wrong and are retracted:

- **"GPUI does not fire a click when the pointer moved."** False.
  `elements/div.rs:2157-2160` only cancels the pending click when a
  `drag_listener` is registered, and Warren's clickable rows use bare
  `on_click`. Drag-selecting inside the sidebar workspace row *did* also
  activate the row. The element now calls `cx.stop_propagation()` on a
  drag-ending mouse-up; its listener runs before the ancestor's in the bubble
  phase, so the click is suppressed.
- **"Selection is per-element: selecting in one block does not clear the other."**
  Stale — the scope registry has enforced one selection at a time since v0.2.0.

Two findings from the gap analysis were also investigated and retracted rather
than "fixed": the below-bounds `index_for_position` payload and the mixed
line-height quad math. See `ui-text-selection-gaps.md` rows A8 and E3.

## The rule (and how to apply it)

**Render copyable read-only text through `app::selectable_text`.** It is the only
place in warren-ui allowed to build a `SelectableText`, because it is where the
copy policy, theme, word rules, right-click routing and autoscroll get attached.

| You are rendering… | Use |
|---|---|
| Copyable read-only prose (messages, reasons, summaries, details, errors) | `sel(id, text)` — or `sel_muted(id, text)` |
| A copyable id, path, URL or shell command | `sel_ident(id, text)` — or `sel_faint(id, text)` / `sel_muted_ident(id, text)` |
| Copyable markdown prose | `markdown::render(..)`, which builds blocks from `sel` / `sel_styled` / `sel_linked` |
| An editable field (forms, the prompt/draft editor) | `TextInput::new` / `TextInput::multiline` |
| Static chrome (section titles, button labels, fixed captions) | a bare `.child("…")` / `muted(..)` / `faint(..)` — selection adds nothing |

Notes:

- `sel*` inherits text **color and size** from the surrounding `div`, so it drops
  in where a string child was with the layout untouched.
- The `id` must be **unique among the parent's children**; in list rows use a
  keyed id like `("task-detail", ix)`.
- Long content inside a scrolling pane should be wrapped in an
  `AutoscrollScope::new(scroll_handle)` so a selection can be dragged past the
  fold. `markdown_view` already does this for the main pane.
- Deciding *whether* a label should be selectable is the table above plus code
  review; the guard only enforces the funnel.

### Enforcement

`scripts/check-selectable-text.sh` fails the build if:

1. `StyledText` or `InteractiveText` appears anywhere in `crates/warren-ui/src`
   (wrapping them is the crate's job now), or
2. `SelectableText::new` appears outside `app/selectable_text.rs`.

Comment-only lines are skipped, so the rule can be documented in prose. It runs
in CI (`quality-and-security.yml`, the `lint-and-test` job) and in
`scripts/pre-pr.sh` (wave 1).

## Surfaces converted

All user-facing copyable text in `app.rs` routes through `sel*`: workspaces
(sidebar + topbar), tasks (title, id, markdown detail), schedules (name, id,
period chip, command), agents, approvals (actuator, reason, source, summary,
draft), doctor, git sync output, the talk-to-warren path and launch command,
workflows (name, args chip, id, markdown prompt), feed (title, tags, id, markdown
body) and the status bar.

New content surfaces should follow the table above. Static chrome stays a bare
`.child("…")`.

### Nesting inside clickable rows

`sel*` is safe inside a clickable container. A **drag** selects text and now
suppresses the row's click; a plain **click** still activates the row (and
selects nothing). A **double-click** selects a word *and* lets the row's click
through, which is what browsers do inside a clickable card.

## Known limits

- **Selection is per-run.** A drag from one run into another selects only within
  the first; there is no cross-run selection document. For a stack of markdown
  blocks that means one gesture per block. This is the largest remaining item —
  see `ui-text-selection-gaps.md` row C2.
- **Markdown copy fidelity.** Blocks are flattened to plain text for the layout,
  so copying a list yields the items with no bullets. The element accepts a
  `copy_source` override, but only for a whole-run selection (there is no offset
  map between rendered and source text), and the markdown renderer does not pass
  one yet.
- **No accessibility tree**, and **no `text/html` clipboard flavor** —
  GPUI 0.2.2 exposes neither.
- **Word segmentation is Latin-biased.** Grapheme clusters are proper UAX #29;
  word runs use the alphanumeric/punctuation/whitespace classification Zed uses,
  which does not segment CJK or Thai.
- **No caret.** Selection can be extended from the keyboard, but there is no
  insertion point of its own, so unmodified arrow keys do nothing here.
- **Row motion needs a painted layout.** `shift`+`↑`/`↓` is a no-op for a run
  that has not painted yet (nothing else is, in practice, since you have to
  click it first).

## Related

- [`ui-text-selection-gaps.md`](ui-text-selection-gaps.md) — the full affordance
  inventory, with what is still open and at what priority.
- [`gpui-selectable-text`](https://github.com/Rfluid/gpui-selectable-text) — the
  crate source, public surface, known limits, and contributor guidance.
- `crates/warren-ui/src/app/text_input.rs` — the editable counterpart, now
  sharing the same boundary core.
- Zed: `crates/markdown/src/markdown.rs`, `crates/gpui/src/elements/text.rs`,
  `crates/editor/src/movement.rs`.
