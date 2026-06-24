---
title: "MCP servers — choosing, wrapping, and recommended servers"
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [manuals, mcp, sensors]
---

# MCP servers

> How warren fronts comms MCPs. Design:
> [`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md). CLI:
> [`cli/mcp-servers.md`](cli/mcp-servers.md).
> Recommended-server pins are still TBD (the table below is a placeholder).

In warren, a **sensor is a wrapped MCP server** and an **actuator is its gated tools**.
You don't bind a hard-coded "Discord sensor"; you register a real MCP server, tell
warren its scope and which tools are outward, and warren fronts it through a proxy so
the agent reaches it **only through warren** — the gate and scope always apply.

## How wrapping works (one paragraph)

You register an upstream MCP (its launch command/env). Warren regenerates the
workspace `.mcp.json` to point the agent at `warren-mcp proxy <id>` instead of the
upstream directly. Read tools pass through (scoped); tools you mark as
**`approval_tools`** become approval-queue items the human edits/approves. See the flow
in [`mcp.md`](mcp.md).

## Scope: restricting which conversations the agent can reach

`scope` is a JSON object keyed by **enforceable dimensions**, each an allow-list of ids:

```json
{ "chats": ["55119999999@s.whatsapp.net"], "channels": ["1234567890"] }
```

Warren enforces this on **every** mediated call (reads and gated sends) — it is the
source of truth for scope, not the upstream MCP:

- A call referencing an id **outside** the allow-list is **denied** — reads and sends.
- A **gated** send that targets **no** in-scope id is **denied** (fail-closed: a send
  must name an allowed conversation).
- A **read** with no scoped argument passes through (so listing/pagination still works).

Each dimension matches a fixed set of upstream argument names: `chats` ←
`chat`/`chat_id`/`chat_jid`/`jid`/`recipient`/`to`; `channels` ←
`channel`/`channel_id`/`channel_jid`. A key warren doesn't know (e.g. Jira `jql`) is
stored but **advisory only** — [`warren doctor`](doctor.md) flags it (`mcp.scope.<id>`)
so you don't mistake it for enforced. Design:
[`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md) "Scope enforcement".

## What makes a "good" MCP for warren

Pick servers that won't fight the agent's context window or the gate:

1. **Pagination / limits.** List tools must support `limit`/`offset` or cursors. An MCP
   that returns "all messages" in one blob floods the agent's context — warren can
   inject defaults, but native support is far better.
2. **Fine-grained scope.** Ideally the MCP can be told "only this chat/channel/JQL". If
   it can't, warren's proxy supplies scope (warren stays the source of truth) — but a
   server that scopes itself is less to misconfigure.
3. **Read/act separation.** Clear, named tools so you can confidently classify which
   are outward (sends/edits/transitions) vs read-only.
4. **Clean auth.** Token/session via env or a bridge integration (not interactive prompts),
   so warren can spawn it headless — including the **re-spawn-on-approve** path.
5. **Maintained + inspectable.** Active repo, readable tool list, no surprise
   network-wide scopes.

## Choosing an MCP when warren has no recommendation

1. Search the MCP registries / the platform's own MCP if it ships one.
2. Score it against the five criteria above. Reject anything that can't paginate or
   can't be classified into read vs act.
3. Identify its **outward tools** (anything that sends, replies, edits, transitions,
   deletes on the remote) → these go in `approval_tools`. **Fail closed:** if unsure
   whether a tool acts outward, mark it gated.
4. Register it (CLI [`cli/mcp-servers.md`](cli/mcp-servers.md) / UI MCP-servers pane),
   set scope, set `approval_tools`.
5. Run [`warren doctor`](doctor.md) — it flags un-proxied entries, unwrapped outward
   tools, and missing-on-PATH commands before you trust it.

## Recommended servers (per platform)

> Placeholder table — concrete pins land with Step 7. Each recommendation will ship a
> default classification (which tools are `approval_tools`) so you don't have to guess.

| Platform | Recommended MCP | Default outward tools (gated) | Notes |
|---|---|---|---|
| WhatsApp | _TBD (bridge-backed)_ | `send_message`, `send_media` | Needs the docker bridge ([guides/docker-bridge.md](guides/docker-bridge.md)); session lives in the bridge, so the MCP shim is re-spawn-safe. |
| Discord | _TBD (official API)_ | `send_message`, `edit_message`, `delete_message` | Official API; easiest to scope to channel ids. |
| Jira | _TBD_ | `comment`, `transition`, `assign` | Reads (search/JQL) pass through; writes gate. |

Until pins land, choose your own per the criteria above and classify outward tools
yourself.

## See also

- [`mcp.md`](mcp.md) — the warren MCP surface + how a tool call becomes an approval.
- [`doctor.md`](doctor.md) — verifying a wrapped server is gate-safe.
- [`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md) — the design.
