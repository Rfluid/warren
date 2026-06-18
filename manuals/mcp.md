---
title: "warren-mcp — the agent's tool surface"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-mcp/src/main.rs
  - path: crates/warren-mcp/src/tools.rs
  - path: crates/warren-core/src/registry.rs
owner: "@rfluid"
tags: [manuals, mcp, agent]
---

# warren-mcp

`warren-mcp` is a small MCP server that gives the workspace **agent** a safe,
scoped way to drive warren — read state, manage its own tasks/schedules, and
**propose** actuator calls — while the human keeps the approval gate.

It's the third surface alongside the CLI and UI ([README.md](README.md)), and
the one that makes "talk to warren" ([guides/task-lifecycle.md](guides/task-lifecycle.md),
F6) actually able to *act* through warren rather than just shell out.

## How it's wired (bootstrap)

When you `warren workspace add`, the scaffold writes a portable `.mcp.json` into
the workspace folder:

```json
{
  "mcpServers": {
    "warren": {
      "command": "warren-mcp",
      "env": { "WARREN_WORKSPACE": "<id>" }
    }
  }
}
```

Any MCP client launched in that folder (Claude Code reads `.mcp.json` from the
project root) starts `warren-mcp` scoped to that one workspace. The file is
**portable** — only the workspace id is baked in; the machine-local
`$WARREN_HOME` is inherited from the launching process (same as the CLI), so the
file is safe to commit and sync across machines.

- Transport: line-delimited JSON-RPC 2.0 on stdio (the MCP stdio transport).
- The server resolves the warren home from `$WARREN_HOME` (else `~/.warren`),
  confirms the workspace exists, then serves. Missing/!exist → exits non-zero.

## The isolation boundary

`warren-mcp` serves exactly **one** workspace (`$WARREN_WORKSPACE`). Tools take
**no workspace argument**, so the agent physically cannot reach across
workspaces — the permission boundary holds by construction.

## What the agent CAN do

| Tool | Effect |
|---|---|
| `task_list` (state?, limit?, offset?) | List tasks, newest first, paginated. |
| `task_get` (id) | One task. |
| `task_create` (title, detail?, source?, checkpoint?) | New task. |
| `task_set_state` (id, state) | open / in_progress / done / dropped. |
| `task_set_trust` (id, auto) | Per-task trust toggle (F10). |
| `queue_list` (only_pending?, limit?, offset?) | **Read** the approval queue. |
| `queue_show` (id) | One approval request. |
| `schedule_list` | List schedules. |
| `schedule_add` (name, command, every_minutes? \| daily_at?) | Add a schedule. |
| `schedule_remove` (id) | Remove a schedule. |
| `sensor_list` | Bound sensors. |
| `sync_status` | Git status. |
| `workspace_info` | This workspace's record. |
| `actuator_propose` (actuator, payload?, draft?, reason?) | Propose any actuator **through the gate**. |

## What the agent CANNOT do (by design)

- **No `queue_approve` / `queue_reject`.** Approving is the human's job. An agent
  that could approve its own proposals would defeat the entire approval queue.
- **No cross-workspace access**, no workspace/agent management, no direct git
  sync or docker control, no `tick`/`run`. Those stay on the human surfaces
  (CLI/UI).

## How proposing respects the gate

`actuator_propose` runs the same decision the CLI/UI does:

- **Internal** (`git.commit`, `task.update`, `memory.write`, …) → auto-fires,
  returns `{"outcome":"executed", …}`.
- **Outward** (`*.send`, `jira.comment`, `jira.transition`, `email.send`) →
  **always** queues, returns `{"outcome":"pending", "id":…, "note":"queued for
  human approval — you cannot approve it yourself"}`. The human then edits the
  draft and approves via [guides/approval-workflow.md](guides/approval-workflow.md).
- Blocked by policy → `{"outcome":"forbidden", …}`.

So the agent drafts and proposes; the wire never fires without a human.

## Run it by hand (debugging)

```bash
# from a clone:
just mcp <workspace>          # WARREN_WORKSPACE=<ws> cargo run -p warren-mcp
# or the installed binary:
WARREN_WORKSPACE=<ws> warren-mcp
```

Then feed it JSON-RPC lines on stdin:

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"task_list","arguments":{"limit":10}}}
```

stdout carries protocol messages only; logs go to stderr.

## Install

`warren-mcp` installs alongside `warren` ([getting-started/install.md](getting-started/install.md));
source builds produce both binaries. It must be on `PATH` for `.mcp.json`'s
`"command": "warren-mcp"` to resolve.
