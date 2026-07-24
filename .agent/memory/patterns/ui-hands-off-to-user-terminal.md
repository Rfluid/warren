---
id: ui-hands-off-to-user-terminal
type: pattern
title: Interactive agent sessions are launched by the user, not spawned headless by the UI
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
discovered: 2026-06-18
source_task: 2026-06-18-001-replace-talk-to-warren-ui-run-with-reveal-manual-launch
source_refs:
  - path: crates/warren-ui/src/app/state.rs
  - path: crates/warren-ui/src/app.rs
owner: "@rfluid"
confidence: high
tags: [ui, gpui, agent, f6, ux]
supersedes: ~
---

# Interactive agent sessions are launched by the user, not spawned headless by the UI

## What
The desktop "Talk to warren" (F6) does NOT run the agent for you. It reveals the
workspace folder (file manager) and surfaces the resolved launch command (no `-p`)
to copy, so the user starts an *interactive* session in their own terminal. The
headless one-shot (`<cmd> -p "$WARREN_PROMPT"`) stays in CLI `warren run` + the
scheduler (`engine.run` / `runner::run_agent`), not the UI.

## Why it matters
Headless `-p` is non-interactive and blocked the GPUI thread until exit. F6 wants
back-and-forth. There is NO portable "open terminal here" command on Linux
(gnome-terminal/konsole/xterm/foot all differ), so auto-launching a terminal is
unreliable — copy-command + reveal-folder is the robust cross-platform path.
Reveal uses `xdg-open` / `open` / `explorer` by `cfg!(target_os=…)`, spawned
fire-and-forget.

## How to apply
For any future UI action that means "start an interactive agent/tool session":
hand the user a copyable command + reveal the folder; don't spawn it headless from
the GUI. Clipboard in GPUI listeners: `cx.write_to_clipboard(ClipboardItem::new_string(s))`.
Resolve the per-workspace command via `engine.registry().agent_command(ws)` — it
carries its own `CLAUDE_CONFIG_DIR`, so cwd=repo_path makes the `.agent/` contract load.
