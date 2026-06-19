# Plan

## Goal
Replace the UI "Talk to warren" headless one-shot run (`state.run_agent` + `agent_prompt`
text box) with a reveal-folder + manual interactive launch affordance.

## Why
Headless `-p` run is non-interactive and blocks the UI thread. F6 wants interactive
back-and-forth. Running the agent yourself in a terminal at the workspace dir gives a
full interactive session; the `.agent/` contract loads from cwd, command carries its own
config. Core `engine.run`/`runner::run_agent` stay (schedules + CLI still need headless).

## Changes
- `state.rs`: drop `run_agent`; add `workspace_launch() -> Option<(path, command)>` and
  `reveal_workspace()` (xdg-open/open/explorer, non-blocking spawn).
- `app.rs`: rewrite `render_agent_box` → path + resolved launch command (no `-p`),
  "Reveal in file manager", "Copy command", "Copy path". Remove `agent_prompt` field+init.
- Docs: `manuals/cli/run-and-tick.md`, `docs/product/user-flows.md` F6.

## Success
- `cargo build -p warren-ui` clean.
- No dangling refs to `run_agent`/`agent_prompt` in UI crate.
- Docs reflect new flow; frontmatter last_verified bumped.
