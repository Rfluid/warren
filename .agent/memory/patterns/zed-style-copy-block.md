---
id: zed-style-copy-block
type: pattern
title: Reusable selectable code block + copy button for agent prompts (GPUI)
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
discovered: 2026-06-18
source_task: 2026-06-19-001-mcp-oriented-sensor-architecture-warren-proxy-gate-workspace-doctor-design-docs
source_refs:
  - path: crates/warren-ui/src/app.rs
  - path: docs/engineering/doctor.md
owner: "@rfluid"
confidence: medium
tags: [ui, gpui, doctor, reuse, design]
supersedes: ~
---

# Reusable selectable code block + copy button for agent prompts (GPUI)

## What
Where the UI shows a command/prompt the user must run elsewhere (doctor's non-fixable
`AgentPrompt`, "Talk to warren" launch command), render it as a **selectable monospace
block with a one-click copy button** — like a code block on github.com / in Zed.
Generalize the clipboard pattern already used in `render_agent_box`
(`cx.write_to_clipboard(ClipboardItem::new_string(text))`) into a single helper, e.g.
`code_block_with_copy(id, text, cx)`.

## Why it matters
The copy-prompt → paste-to-agent → `doctor_fix` loop is the bridge between "warren found
a problem it can't auto-fix" and "the agent fixed it." It only works if copying is
frictionless and the text is exact (no manual retyping of a multi-line prompt). One
shared helper keeps every such block consistent (status note on copy, monospace, select).

## How to apply
Building any UI affordance that hands the user a command/prompt to run elsewhere: use
the shared copy-block, don't roll a bespoke one. Copy via
`cx.write_to_clipboard(ClipboardItem::new_string(..))` in a `cx.listener`, then
`this.state.note("… copied")`. Related: [[ui-hands-off-to-user-terminal]],
[[doctor-extensibility]].
