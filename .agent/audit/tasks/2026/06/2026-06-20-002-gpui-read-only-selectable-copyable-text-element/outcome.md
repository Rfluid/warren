---
task_id: 2026-06-20-002-gpui-read-only-selectable-copyable-text-element
result: success
ended: 2026-06-20T20:10:00Z
---

# Outcome

## Result
Shipped a read-only, drag-selectable, copy-on-release text element for the GPUI
UI, layout untouched (no `div` → input). Build/lint/test green; pattern
documented and grep-enforced.

## What shipped
- `crates/warren-ui/src/app/selectable_text.rs` — `SelectableText` element
  (wraps `StyledText`; selection state via `with_element_state`) + `sel` helper.
- `crates/warren-ui/src/app.rs` — `sel_muted`/`sel_faint` helpers; converted
  every copyable surface: workspace name/id/meta (sidebar + topbar), task
  title/id/detail, agent name + id·kind·command, approval reason/source/summary
  + outgoing draft, doctor title/id/detail + agent-prompt copy block, git status,
  Talk-to-warren path/command, and the status-bar footer (errors).
- `docs/engineering/ui-selectable-text.md` (+ `docs/README.md` index row).
- `scripts/check-selectable-text.sh`; wired into `quality-and-security.yml` and
  `scripts/pre-pr.sh`.

## What was learned
- The crux is NOT the selection math but layout height: `request_layout` runs
  before bounds are known. Wrapping `StyledText` (measured layout) sidesteps it
  entirely and hands you a `TextLayout` for hit-testing. See memory pattern
  [[gpui-selectable-readonly-text]].
- Stateless interactive GPUI elements keep cross-frame state in
  `with_element_state` as `Rc<…>` cells shared into paint-time mouse listeners —
  no entity required (unlike `text_input.rs`, which is editable so needs one).

## Follow-ups
- Visual QA on a display (drag, multi-row highlight, middle-click paste on X11).
- If a real markdown renderer lands, layer selection over its rich runs the way
  Zed does, reusing this machinery instead of a second path.
- Optional: clear other blocks' highlights on a new mouse-down for one-selection
  -at-a-time feel.
