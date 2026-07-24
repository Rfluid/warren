---
title: "CLI: warren agent"
status: current
version: 0.2.0
last_updated: 2026-06-22
last_verified: 2026-06-22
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

# Codex (OpenAI): interactive runs use `codex`, headless use `codex exec`.
warren agent add codex --kind codex

# A custom backend: any command, interactive or detached.
warren agent add notify --kind custom --command 'my-notifier' --headless --prompt stdin
```

| Flag | Default | Meaning |
|---|---|---|
| `--kind <k>` | `claudecode` | Backend kind: `claudecode`, `codex`, or `custom`. |
| `--name <s>` | kind's label | Human-readable name. |
| `--command <s>` | kind's default (`claude`/`codex`) | Launch command. Carries its own login/config. **Required for `custom`.** |
| `--headless` | off | `custom` only: run detached/headless instead of an interactive (tmux, resumable) session. |
| `--prompt <p>` | `positional` | `custom` only: how the prompt is delivered — `positional`, `stdin`, `env`, or `flag:<flag>` (e.g. `flag:-p`). |

The `--command` is the key to **per-workspace Claude subscriptions**: point each
agent at an isolated `CLAUDE_CONFIG_DIR` and bind the right agent to each
workspace. The first agent ever added becomes the default.

**Kinds.** `claudecode` mints a resumable `--session-id`/`--name` and passes the
prompt with `-p` (headless) or positionally (interactive). `codex` runs
`codex exec <prompt>` headless and `codex <prompt>` interactive. `custom` runs an
arbitrary command however you configure it (`--headless`, `--prompt`); an
interactive custom agent runs in a resumable tmux session, a headless one spawns
detached with its output appended to a run log under `.agent/audit/runs/`.

**Picking the agent per run.** A workspace has a default agent, but a
[workflow](workflow.md) (`--agent`) and a [schedule](schedule.md) (`--agent`) can
each override it. Resolution order at run time: schedule → workflow → workspace.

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
