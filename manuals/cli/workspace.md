---
title: "CLI: warren workspace"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/registry.rs
owner: "@rfluid"
tags: [manuals, cli, workspace]
---

# `warren workspace`

Manage workspaces — the isolation boundary (folder + remote + agent + sensors +
policy). See [../concepts.md](../concepts.md).

## `workspace add <id> <path>`

Register **and scaffold** a new workspace (flow F1).

```bash
warren workspace add work ~/warren/work \
    --name "Work" \
    --agent claude \
    --remote git@github.com:me/warren-work.git
```

| Arg / flag | Meaning |
|---|---|
| `<id>` | Stable id, e.g. `work`. Must be unique. |
| `<path>` | Folder to use as the workspace repo (created if absent). |
| `--name <s>` | Human-readable name (defaults to the id). |
| `--agent <id>` | Agent backend to run (must exist in the registry; defaults to the registry default, `claude`). |
| `--remote <url>` | Git remote to auto-push to (optional). |

On add, Warren lays down `.agent/` (memory/audit/context dirs), the
`AGENTS.md`/`AGENT.md`/`CLAUDE.md` entrypoints, `state/`, a `.gitignore`, opens
the per-workspace SQLite store, exports initial text state, and makes the first
commit (+ sets the remote if given). Bind a sensor next
([sensor.md](sensor.md)).

> The agent is **agent-agnostic**: the scaffolded folder carries the standard
> entrypoints. "Talking to warren" = running your agent inside that folder
> ([run-and-tick.md](run-and-tick.md)).

## `workspace list`

```bash
warren workspace list
# work         Work                 agent=claude       sensors=0 /home/me/warren/work
```

Columns: id, display name, agent, sensor count, repo path.

## `workspace show <id>`

Pretty-prints the full workspace record (id, paths, agent ref, sensors, approval
policy, remote) as JSON.

```bash
warren workspace show work
```

## `workspace remove <id>`

Removes the workspace from the machine registry. **Leaves the folder on disk** —
your git history, state, and audit trail are untouched; only the registry entry
goes.

```bash
warren workspace remove work
```

## Notes

- The registry is machine-local at `$WARREN_HOME/registry.json` (default
  `~/.warren/`). Override per-command with the global `--home <dir>` flag.
- A default `claude` agent (command `claude`) is seeded on first run so a fresh
  install works out of the box.
