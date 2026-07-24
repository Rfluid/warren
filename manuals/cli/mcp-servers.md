---
title: "CLI: warren mcp (register + wrap MCP servers)"
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [manuals, cli, mcp, sensors]
---

# `warren mcp`

> Replaces `warren sensor` ([`sensor.md`](sensor.md)). Design:
> [`docs/engineering/mcp-proxy.md`](../../docs/engineering/mcp-proxy.md). Choosing a
> server: [`../mcp-servers.md`](../mcp-servers.md).

Register an upstream MCP server and tell warren how to **wrap** it — scope + which tools
are gated. A wrapped read-only server is a **sensor**; its gated tools are **actuators**.

## `warren mcp add <workspace> <id> <command> [--arg=… --env=K=V]`

```bash
warren mcp add work whatsapp whatsapp-mcp --arg=--session --arg=/path/to/session --env=TOKEN=abc
```

| Arg | Meaning |
|---|---|
| `<workspace>` | Workspace to register the server in. |
| `<id>` | Short id (becomes the `.mcp.json` proxy entry name, e.g. `whatsapp`). |
| `<command>` | The upstream MCP launch program. |
| `--arg=<v>` | One argument to the program (repeatable). Use `=` so leading-dash values parse. |
| `--env=K=V` | One environment var (repeatable). |

Then set the wrap policy:

```bash
warren mcp wrap work whatsapp \
  --approval-tool send_message --approval-tool send_media \
  --scope '{"chats":["55119999999@s.whatsapp.net"]}'
```

- `--approval-tool` (repeatable) → tools that must pass the human gate. **Fail closed:**
  anything you don't classify as read is treated as gated.
- `--scope` → JSON allow-list warren **enforces** on reads and sends. Keyed by
  enforceable dimensions — `chats` and `channels` (an out-of-scope id is denied; a gated
  send must target an in-scope id). Other keys (e.g. `jql`) are advisory only; `warren
  doctor` flags them. See [`../mcp-servers.md`](../mcp-servers.md) "Scope".

Adding/wrapping regenerates `.mcp.json` so the agent reaches the server **only** through
`warren-mcp proxy <id>`.

## `warren mcp list <workspace>`

```bash
warren mcp list work
# whatsapp   cmd=whatsapp-mcp   gated=[send_message,send_media]   scope=1 chat
```

## `warren mcp remove <workspace> <id>`

Removes the registration and its `.mcp.json` proxy entry.

## After any change: run doctor

```bash
warren doctor work        # confirms no un-proxied/un-wrapped/missing-on-PATH issues
```

See [`doctor.md`](doctor.md). Surfaces: same ops in the UI **MCP servers** pane; the
agent can *read* the list over MCP but cannot register/wrap (setup is a human op).
