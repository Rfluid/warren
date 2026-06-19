---
title: "Guide: bind sensors"
status: superseded
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-core/src/sensors.rs
  - path: docs/product/user-flows.md
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [manuals, guide, sensor, superseded]
---

# Bind sensors — choose what Warren sees (F2)

> **Superseded by wrapped MCP servers.** A sensor is now a registered MCP server warren
> fronts through its proxy — set it up with [`warren mcp`](../cli/mcp-servers.md) (concepts
> in [`../mcp-servers.md`](../mcp-servers.md), design in
> [`../../docs/engineering/mcp-proxy.md`](../../docs/engineering/mcp-proxy.md)). The
> enum-based `warren sensor` flow below still works during migration but is being removed.

Goal: scope exactly which conversations the workspace agent may observe.

## The rule

Permission is a **workspace binding**, not a global grant. Warren reads **all
messages in the channels/chats you bind — and only those**. Never all channels,
never anything unbound. Sensors are pull-only and hold no ability to act.

## Bind

```bash
warren sensor add work discord  123456789012345678         # a Discord channel id
warren sensor add work whatsapp 55119999999@s.whatsapp.net # a WhatsApp chat JID
warren sensor add work jira     "project = OPS AND status = Open"
```

The third argument (scope key) *is* the permission: a channel id, a chat JID, or
a JQL query. Bind several to widen what one workspace watches.

## Verify

```bash
warren sensor list work
```

## What happens on a tick

On `warren tick` (or a scheduled run), bound sensors poll for new messages since
their last **cursor** (last-seen id, persisted per binding) and hand them to the
agent. The agent turns them into:

- **outward followups** → drafts in the approval queue
  ([approval-workflow.md](approval-workflow.md)), and/or
- **work items** → tasks in the task list ([../cli/task.md](../cli/task.md)).

## Status / caveats

- The sensor trait + cursor plumbing exist and are pull-only by construction;
  the live **Discord / WhatsApp / Jira adapters** are still being wired
  (roadmap Step 3). A fixture sensor covers the cursor logic today.
- **WhatsApp** uses an unofficial-API bridge that runs as a docker compose
  Warren supervises — bring it up first:
  [docker-bridge.md](docker-bridge.md).
- Tighten scope to the minimum you actually need; every bound channel is data
  the agent can read.
