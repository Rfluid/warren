---
title: "Warren — read-only selectable text (GPUI)"
status: current
version: 0.2.0
last_updated: 2026-06-23
last_verified: 2026-06-29
source_refs:
  - path: crates/warren-ui/src/app/selectable_text.rs
  - path: crates/warren-ui/src/app/markdown.rs
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-ui/src/app/text_input.rs
  - path: scripts/check-selectable-text.sh
owner: "@rfluid"
tags: [docs, ui, gpui, text]
---

# Read-only selectable text

> **Status: implemented** (2026-06-20). The element lives in
> `crates/warren-ui/src/app/selectable_text.rs`; the rule is grep-enforced by
> `scripts/check-selectable-text.sh` (CI + `pre-pr.sh`).

## The problem

In GPUI a plain `div().child("…")` renders its string through the framework's
internal `StyledText`, but hides the `TextLayout`. With no layout handle there
is no hit-testing, so the user **cannot drag-select or copy** the text. Warren
shows a lot of agent-provided content this way (approval reasons, outgoing
message drafts, task details, agent ids/commands), and none of it was
copyable.

The naive fix — wrap the text in our editable `TextInput` — is wrong:

- It turns a label into a **focusable, IME-driven input**: caret, keystroke
  handling, focus stealing, the whole `EntityInputHandler` machine.
- It forces the **call site to restructure** (`div` child → a stored
  `Entity<TextInput>`), and every such block would need its own entity even for
  dynamic list rows.

We want selection **without changing the component type or the surrounding
layout** — a leaf you drop into an existing `div` exactly where a string went.

## How Zed does it

Zed never uses an editor for this. In `crates/markdown/src/markdown.rs`
(its markdown preview and agent message history), it paints a selection
highlight and runs mouse handlers on top of a laid-out `RenderedText` — a
read-only element. Selection state is a small `{ start, end, … }` struct;
mouse-down anchors, mouse-move extends (`index_for_position` maps pixels →
byte offset), and copy slices the source by the selected range. GPUI's own
`InteractiveText` (`crates/gpui/src/elements/text.rs`) uses the same shape:
it wraps `StyledText` and keeps interaction state in per-element state.

## Warren's element

`SelectableText` is the **minimum** version of that pattern, built on the
primitives crates.io GPUI 0.2.2 already ships — no `editor` crate, no
`markdown` crate:

- It **wraps `StyledText`**, so wrapping, auto-height and glyph painting come
  free via `request_measured_layout`. We delegate `request_layout` / `prepaint`
  / glyph `paint` straight to it and read its `TextLayout`.
- It adds exactly three things in `paint`:
  1. a **drag-select gesture** — mouse-down anchors at
     `TextLayout::index_for_position`, mouse-move extends the ordered range;
  2. a **painted highlight** — one quad per visual row, from
     `TextLayout::position_for_index` + `line_height()` + `bounds()`;
  3. **copy-on-release** — on mouse-up a non-empty selection is written to the
     system clipboard (and, on Linux, the X11/Wayland *primary* selection for
     middle-click paste).
- Selection state (`anchor`, ordered `range`, `dragging`) lives in
  **per-element state** keyed by the caller's `ElementId`, held as `Rc<…>`
  cells so the paint-phase mouse listeners and the next frame's highlight share
  it. This is the same mechanism `InteractiveText` uses
  (`Window::with_element_state`). **No focus handle, no entity, no
  `TextInput`.**

### Why copy-on-release (not Ctrl-C)

A focus-bound `Ctrl-C` would require the element to be focusable — exactly what
we are avoiding. Copying the moment a drag finishes is what lets read-only text
be "selected to copy" with no focus, on every platform. It only fires on a
deliberate drag (non-empty selection); a plain click selects nothing and copies
nothing. Trade-off: a drag overwrites the clipboard — acceptable for a viewer,
and documented here so it is a choice, not a surprise.

### Known limitations

- Selection is **per-element**: selecting in one block does not clear the
  highlight in another. Fine for short content blocks; revisit if we ever
  render one long flowing document.
- A drag that **leaves** the element keeps extending (good), but selection is
  still bounded by that element's text — there is no cross-element selection
  merge (Zed's markdown does this; we do not need it yet).
- Inline **style runs** (bold/italic/code/links) are supported via
  `sel_styled` — the markdown renderer (`app/markdown.rs`) paints them as
  highlight runs over a single selectable block, the way Zed layers selection
  over `RichText`. Gaps inherit the surrounding text style. Selection is still
  per-block (one text layout per markdown block; no cross-block merge).

## The rule (and how to apply it)

**Render copyable read-only text through `app::selectable_text`.** It is the
only sanctioned place to construct GPUI's `StyledText` / `InteractiveText`.

| You are rendering… | Use |
|---|---|
| Copyable read-only content (agent messages, reasons, summaries, ids, commands, details, errors) | `sel(id, text)` — or the styled twins `sel_muted(id, text)` / `sel_faint(id, text)` |
| Copyable markdown prose (Feed brief bodies) | `markdown::render(..)`, which builds blocks from `sel` / `sel_styled(id, text, runs)` |
| An editable field (forms, the prompt/draft editor) | `TextInput::new` / `TextInput::multiline` (see `text_input.rs`) |
| Static chrome (section titles, button labels, fixed captions) | a bare `.child("…")` / `muted(..)` / `faint(..)` — selection adds nothing |

Notes:

- `sel*` inherits text **color and size** from the surrounding `div`, so it
  drops in where a string child was with the layout untouched.
- The `id` must be **unique among the parent's children**; in list rows use a
  keyed id like `("task-detail", ix)`.
- Decide *whether* a label should be selectable by the table above — the guard
  does not (and cannot) make that judgement; it only enforces the funnel.

### Enforcement

`scripts/check-selectable-text.sh` fails the build if `StyledText` or
`InteractiveText` appears in `crates/warren-ui/src` outside
`app/selectable_text.rs`. It runs in CI (`quality-and-security.yml`, the
`lint-and-test` job) and in `scripts/pre-pr.sh` (wave 1, gates wave 2). This is
a narrow funnel rule with near-zero false positives; the "which labels" call
stays with the checklist above and code review.

## Surfaces converted

All user-facing copyable text in `app.rs` now routes through `sel*`:

- **Workspaces** — sidebar name + `id · agent` meta; topbar name + `path · agent
  · remote` meta.
- **Tasks** — title, id, and detail rendered as markdown (`app/markdown.rs`),
  collapsed at block boundaries with a see-more toggle.
- **Schedules** — name, id, period/spec chip (`sel_chip`), and the `$ command`
  prompt.
- **Agents** — display name, the `id · kind · command` line.
- **Approvals** — actuator name, reason, source, summary, the outgoing message
  draft.
- **Doctor** — check title, id, detail, and the agent-prompt copy block.
- **Git sync** — the `git status` output.
- **Talk to warren** — the workspace folder path and launch command.
- **Workflows** — name, args chip, id, plus the agent prompt rendered as
  markdown (`app/markdown.rs`), collapsed at block boundaries with a see-more
  toggle.
- **Feed** — brief title/tags/id, plus the body rendered as markdown
  (`app/markdown.rs`: headings, lists, code, quotes, rules, and inline
  bold/italic/code/strike/links), collapsed at block boundaries with a
  see-more toggle.
- **Status bar** — the footer status line (also where errors surface).

New content surfaces should follow the table above. Static chrome (section
titles, button/tab labels, fixed captions) stays a bare `.child("…")`.

### Nesting inside clickable rows

`sel*` is safe inside a clickable container (e.g. the sidebar workspace row,
which selects the workspace on click). A **drag** selects text; a plain **click**
still activates the parent — GPUI does not fire a click when the pointer moved.
The only cosmetic effect is an I-beam cursor over the text span.

## Related

- `crates/warren-ui/src/app/text_input.rs` — the editable counterpart (single-
  and multi-line), and the offset↔pixel math this mirrors.
- Zed: `crates/markdown/src/markdown.rs`, `crates/gpui/src/elements/text.rs`.
