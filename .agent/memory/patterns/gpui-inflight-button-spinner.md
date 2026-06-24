---
id: gpui-inflight-button-spinner
type: pattern
title: GPUI in-flight button spinner — flag → notify → spawn-with-floor → run → clear
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
discovered: 2026-06-24
source_task: 2026-06-24-004-add-integration-start-stop-lifecycle-button-spinner-feedback
source_refs:
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-ui/src/app/state.rs
owner: "@rfluid"
confidence: medium
tags: [ui, gpui, async, feedback]
---

# GPUI in-flight button spinner

## What
To give a button immediate "working…" feedback in the GPUI UI: keep in-flight
state on `AppState` (a `bool` like `refreshing`, or a `HashMap<id, Op>` for
per-row buttons), then a view method does: set in-flight → `cx.notify()` (the
spinner paints this frame) → `cx.spawn` a task that awaits a ~400ms
`background_executor().timer` floor (so the spinner is perceptible) → run the
(blocking) work inside `this.update(...)` → clear in-flight → `cx.notify()`.
Render the active control with the `spinner(id, fg)` helper (animated SVG)
swapped in beside/over its label; dim the row's other controls
(`.opacity(0.4).cursor_default()`) and drop their `on_click`. See
`start_refresh` (single `bool`) and `start_integration_op` + `int_button`
(per-id map) for the two shapes.

## Why it matters
A naive `on_click` that calls the engine synchronously blocks the main thread
for the whole op with zero feedback — the UI just freezes. This pattern paints
the spinner before the work starts and guarantees a minimum visible duration.
Caveat: the op still runs on the main thread, so the spinner freezes *during*
the op itself; it animates only across the floor. Truly continuous animation
needs the work off the main thread (engine reachable from a background task).

## How to apply
Reach for this whenever a button triggers slow/blocking work (docker compose,
shell-out, disk/network). Use a `bool` for a singleton action (refresh) and a
`HashMap<String, Op>` keyed by row id when buttons repeat per list item; guard
re-clicks while busy and clear the in-flight state on workspace switch so stale
spinners don't persist. Related: [[gpui-selectable-readonly-text]].
