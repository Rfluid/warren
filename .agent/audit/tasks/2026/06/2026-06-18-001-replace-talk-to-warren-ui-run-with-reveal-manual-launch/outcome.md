# Outcome

Done. UI "Talk to warren" no longer runs a headless `-p` prompt.

## Changes
- `crates/warren-ui/src/app/state.rs`: removed `run_agent`; added
  `workspace_launch() -> Option<(path, command)>` (resolves agent command via
  `engine.registry().agent_command`) and `reveal_workspace()` (xdg-open/open/
  explorer, non-blocking spawn).
- `crates/warren-ui/src/app.rs`: rewrote `render_agent_box` → shows workspace
  path + resolved launch command (no `-p`), with "Reveal in file manager",
  "Copy command", "Copy path" (clipboard via `cx.write_to_clipboard`). Removed
  `agent_prompt` field + init. Added `ClipboardItem` import.
- Docs: `manuals/cli/run-and-tick.md` (headless-vs-interactive note + UI ref),
  `docs/product/user-flows.md` F6 rewrite. Both last_verified → 2026-06-18.

## Verify
- `cargo build -p warren-ui` clean. `cargo clippy -p warren-ui` no issues.
- Core `runner::run_agent` + `engine.run` untouched (CLI `warren run` + scheduler
  still use headless one-shot).

## Notes / follow-ups
- "Open terminal here" deliberately NOT added: no portable terminal-launcher on
  Linux. Copy-command + reveal-folder is the robust cross-platform path.
- Reveal is fire-and-forget; if no file manager registered for xdg-open it errors
  to the status bar but does not block.
