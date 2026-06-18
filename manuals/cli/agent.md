---
title: "CLI: warren agent"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/registry.rs
owner: "@rfluid"
tags: [manuals, cli, agent]
---

# `warren agent`

Manage **agent backends** — the launch commands warren uses to run an agent.
Agents are machine-local (live in `$WARREN_HOME/registry.json`, not in a
workspace) and reused across workspaces; a workspace points at one by id
(`workspace add --agent <id>`). This is the CLI counterpart of the UI's Agents
pane.

A default `claude` agent (command `claude`, kind `claudecode`) is seeded on
first run, so a fresh install works without touching this.

## `agent list`

```bash
warren agent list
# claude           Claude Code    claude  (default)
```

Columns: id, display name, command, `(default)` marker.

## `agent add <id>`

```bash
warren agent add claude-work \
    --name "Work (sub A)" \
    --kind claudecode \
    --command 'CLAUDE_CONFIG_DIR=~/.warren/creds/work claude'
```

| Flag | Default | Meaning |
|---|---|---|
| `--kind <k>` | `claudecode` | Backend kind (only `claudecode` today). |
| `--name <s>` | kind's label | Human-readable name. |
| `--command <s>` | kind's default (`claude`) | Launch command. Carries its own login/config. |

The `--command` is the key to **per-workspace Claude subscriptions**: point each
agent at an isolated `CLAUDE_CONFIG_DIR` and bind the right agent to each
workspace. The first agent ever added becomes the default.

## `agent remove <id>`

```bash
warren agent remove claude-work
```

Refuses if a workspace still references the agent. If you remove the current
default, the first remaining agent is promoted.

## `agent default <id>`

```bash
warren agent default claude-work
```

Marks one agent as the default for **new** workspaces (clears the flag on the
rest). Existing workspaces keep their explicit binding.

## Related

- Bind an agent to a workspace: [workspace.md](workspace.md) (`--agent`).
- How the launch command runs (cwd, headless prompt, `WARREN_AGENT_CMD`):
  [run-and-tick.md](run-and-tick.md).
