---
title: "warren-mcp — the agent's tool surface"
status: current
version: 0.1.0
last_updated: 2026-07-07
last_verified: 2026-07-07
source_refs:
  - path: crates/warren-mcp/src/main.rs
  - path: crates/warren-mcp/src/tools.rs
  - path: crates/warren-mcp/src/proxy.rs
  - path: crates/warren-core/src/registry.rs
  - path: docs/engineering/mcp-proxy.md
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

> **Warren is the agent's *only* MCP.** `warren-mcp` also runs in a **proxy mode**
> (`warren-mcp proxy <server>`) that fronts upstream comms MCPs
> (WhatsApp/Discord/Jira), so every comms tool also passes warren's scope + gate. See
> [Proxy mode](#proxy-mode) below and
> [`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md).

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
| `task_list` (state?, limit?, offset?) | List tasks, newest first, paginated. `state` is an array of states (union); a bare string also works; omit for all. |
| `task_get` (id) | One task. |
| `task_create` (title, detail?, source?, checkpoint?) | New task. |
| `task_set_state` (id, state) | open / in_progress / done / dropped. |
| `task_set_trust` (id, auto) | Per-task trust toggle (F10). |
| `task_delete` (id) | Permanently delete a task. Irreversible. |
| `feed_post` (title, body, source?, tags?) | Post a read-only **brief** (digest) to the feed. Internal/auto — never gated. |
| `feed_edit` (id, title?, body?, source?, tags?) | **Revise** a brief in place. Omitted fields are left untouched; `tags: []` clears tags. |
| `feed_list` (unread_only?, limit?, offset?) | List feed briefs (dedup before posting). |
| `feed_get` (id) | One brief. |
| `feed_delete` (id) | Permanently delete a brief. Irreversible. |
| `queue_list` (only_pending?, limit?, offset?) | **Read** the approval queue. |
| `queue_show` (id) | One approval request. |
| `queue_edit` (id, draft?, payload?, reason?) | **Revise** a still-pending request in place. Stays pending — not an approve, sends nothing. Actuator/state not editable. |
| `schedule_list` | List schedules. |
| `schedule_add` (name, workflow_id, cron, agent?, wake?) | Add a workflow schedule using a five-field UTC cron expression. |
| `schedule_remove` (id) | Remove a schedule. |
| `schedule_set_wake` (id, wake) | Toggle a schedule's wake-from-suspend flag. Re-run `warren timer wake-sync` (sudo) after. |
| `sensor_list` | Registered MCP servers / sensors (read). |
| `sync_status` | Git status. |
| `workspace_info` | This workspace's record. |
| `actuator_propose` (actuator, payload?, draft?, reason?) | Propose any actuator **through the gate**. |
| `doctor_check` | Run the workspace doctor; return the check report. |
| `doctor_fix` (check) | Apply a deterministic doctor fix by check id. Internal-only (no outward act / no gate bypass), so it's allowed on MCP. |

## What the agent CANNOT do (by design)

- **No `queue_approve` / `queue_reject`.** Approving is the human's job. An agent
  that could approve its own proposals would defeat the entire approval queue.
  (The agent *may* `queue_edit` a pending request — revising a draft keeps it
  pending and still needs a human, so it is not a gate bypass.)
- **No cross-workspace access**, no workspace/agent management, no direct git
  sync or docker control, no `tick`/`run`. Those stay on the human surfaces
  (CLI/UI) — except **global mode** (below) deliberately exposes cross-workspace
  reads + workspace/agent/MCP-server management (still never approve/reject).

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

## Global (management) mode

Set the `warren` server's `WARREN_WORKSPACE` to `*` (or leave it unset) and `warren-mcp`
serves a **management control plane** instead of one workspace:

- **Workspace management**: `workspace_list`, `workspace_show`, `workspace_add`,
  `workspace_remove`.
- **Agent management**: `agent_list`, `agent_add`, `agent_remove`, `agent_default`.
- **MCP-server management**: `mcp_add`, `mcp_list`, `mcp_remove` (per workspace).
- **Every per-workspace tool** (`task_*`, `queue_list`/`queue_show`, `schedule_*`,
  `actuator_propose`, `doctor_check`/`doctor_fix`, `sync_status`, …) — now with a required
  **`workspace`** argument to pick the target.

This is privileged on purpose (it reaches across workspaces — useful for orchestration and
for driving warren's own development). The human gate is unchanged: there is still **no
`queue_approve`/`queue_reject`** (invariant 2 is global, not per-workspace).

Wire it (e.g. to use warren from its own dev repo) with a committed `.mcp.json`:

```json
{ "mcpServers": { "warren": { "command": "warren-mcp", "env": { "WARREN_WORKSPACE": "*" } } } }
```

The warren source repo ships exactly this `.mcp.json`, so an agent working on warren can
create/manage workspaces and exercise the tools directly. (MCP servers load at client
start — restart your MCP client after adding it.)

## Proxy mode

> Design: [`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md).

When you register an upstream comms MCP ([`mcp-servers.md`](mcp-servers.md)), warren
writes it to the workspace `.mcp.json`. The upstream launch config + scope/gating
policy live under the **`warrenServers`** key (the source of truth, kept portable
and git-syncable); warren derives a `warren-mcp proxy <id>` stub under
`mcpServers` so Claude Code reaches it only through the proxy:

```json
{
  "mcpServers": {
    "warren":   { "command": "warren-mcp", "env": { "WARREN_WORKSPACE": "<id>" } },
    "whatsapp": { "command": "warren-mcp", "args": ["proxy","whatsapp"],
                  "env": { "WARREN_WORKSPACE": "<id>" } }
  },
  "warrenServers": {
    "whatsapp": {
      "command": "node",
      "args": ["integrations/whatsapp/shim/index.js"],
      "env": { "BRIDGE_URL": "http://localhost:8080" },
      "wrap": {
        "approval_tools": ["send_message"],
        "read_tools": "rest",
        "scope": { "chats": ["<allowed-jid>"] }
      }
    }
  }
}
```

`command` is portable (a bare name resolves via `PATH`; `args` are relative to the
workspace root, where the proxy sets the working directory); `env` values may use
`${VAR}`. Edit scope/gating here (or via `warren mcp wrap`), not in the registry.

`warren-mcp proxy whatsapp` spawns the upstream MCP and mediates every call:

- **Read tools** (e.g. `whatsapp__list_messages`) pass through, scoped to what you
  allowed (and with sane pagination defaults so the agent's context isn't flooded).
- **Act tools** in the server's `approval_tools` (e.g. `whatsapp__send_message`) do
  **not** forward. Warren creates an approval (`actuator = mcp:whatsapp.send_message`,
  draft = the message text) and returns `{"outcome":"pending","id":…}`. On human
  approve, **warren-core re-spawns the upstream MCP** and makes the real call with your
  edited payload.

So a **wrapped** MCP obeys the same two-class gate — the agent still cannot
`queue_approve`/`queue_reject`, and reaches a wrapped server only through warren.

You can also wire a **direct** MCP (a plain `mcpServers` entry, no `warrenServers`
def) the agent reaches without warren — handy for read-only/external services
(e.g. an HTTP MCP). Direct servers bypass warren's gate + scope by design;
`warren doctor` lists them as an informational note (`mcp.direct-servers`), not a
failure. Wrap any MCP that can send or edit.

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
