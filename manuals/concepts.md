---
title: Warren concepts (the short version)
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
source_refs:
  - path: crates/warren-types/src/lib.rs
  - path: docs/product/user-flows.md
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [manuals, concepts]
---

# Concepts

The core ideas every other manual assumes. Full design lives in
[`docs/product/user-flows.md`](../docs/product/user-flows.md) and
[`docs/engineering/architecture.md`](../docs/engineering/architecture.md).

## Workspace

The isolation boundary. A workspace is **a folder + a git remote + an agent +
bound sensors + a policy**. Switching workspace switches everything: its own
config, credential/subscription, sensors, and history. The registry of
workspaces lives machine-locally at `$WARREN_HOME/registry.json` (default
`~/.warren/`) and is *not* synced; each workspace's durable state lives inside
its own folder and *is* git-synced.

## Sensor (= a wrapped MCP server)

A **pull-only** observer over specific channels/chats. Concretely it is a real upstream
comms MCP (WhatsApp/Discord/Jira) that warren **fronts through a proxy**: read tools
observe only within the scope you set, act tools become approvals, and the agent reaches
the MCP **only through warren**. Warren — not the upstream MCP — is the source of truth
for scope + the gate. Until you register one, the agent observes nothing. (Design:
[`docs/engineering/mcp-proxy.md`](../docs/engineering/mcp-proxy.md); the old
enum-based `warren sensor` is being replaced by `warren mcp`.)

## Task

A unit of work, with state `Open` / `InProgress` / `Done` / `Dropped`. Born from
a message, from you, or from the agent. Stored in SQLite, git-synced as text. A
task is a durable **record**, not a job — creating one runs nothing, and state
only advances when you or the agent move it. Full detail:
[guides/task-lifecycle.md](guides/task-lifecycle.md).

## Brief (the Feed)

A read-only digest the agent posts for you to **read** — a metrics recap, a
dashboard summary, a conversation digest. The third agent-output class: a Task is
something to *do*, an Approval is something to *send*, a Brief is something to
*read*. It carries no action and never touches the gate; its only state is read /
unread. Stored in SQLite, git-synced as text. See [cli/feed.md](cli/feed.md) and
[`docs/engineering/feed.md`](../docs/engineering/feed.md).

## Approval

A gated actuator call — the safety core. Anything the agent wants to *do*
becomes an approval request. The policy decides: fire automatically, queue for
you, or forbid.

## Trust model (two classes)

The single most important rule:

1. **Outward comms** (`whatsapp.send`, `discord.send`, anything `*.send`, plus
   `jira.comment` / `jira.transition` / `email.send`) → **always require human
   approval**. Warren drafts; you edit the exact text; on approve, Warren sends
   it on the wire. This can **never** be relaxed to silent send.
2. **Internal work** (`git.commit`, `task.create`, `task.update`,
   `memory.write`) → **auto by default**, toggle to require-approval per task.

So: a hallucinating or compromised agent still cannot send anything outward
without your edit-and-approve. See [guides/approval-workflow.md](guides/approval-workflow.md).

## Doctor

The workspace health check. Asks "is this a well-formed warren workspace?" — `.mcp.json`
gate-safe, `.agent/` contract present, secrets gitignored, MCP servers wrapped. Fixes
the deterministic problems on a click and hands you a copyable agent prompt for the
rest. See [doctor.md](doctor.md).
