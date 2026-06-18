---
title: Warren concepts (the short version)
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-types/src/lib.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [manuals, concepts]
---

# Concepts

The five ideas every other manual assumes. Full design lives in
[`docs/product/user-flows.md`](../docs/product/user-flows.md) and
[`docs/engineering/architecture.md`](../docs/engineering/architecture.md).

## Workspace

The isolation boundary. A workspace is **a folder + a git remote + an agent +
bound sensors + a policy**. Switching workspace switches everything: its own
config, credential/subscription, sensors, and history. The registry of
workspaces lives machine-locally at `$WARREN_HOME/registry.json` (default
`~/.warren/`) and is *not* synced; each workspace's durable state lives inside
its own folder and *is* git-synced.

## Sensor

A **pull-only** observer bound to specific channels/chats (Discord channel,
WhatsApp chat, Jira JQL). It reads only what you bind — never anything else, and
it can never act. Until you bind a sensor, the agent observes nothing.

## Task

A unit of work, with state `Open` / `InProgress` / `Done` / `Dropped`. Born from
a message, from you, or from the agent. Stored in SQLite, git-synced as text. A
task is a durable **record**, not a job — creating one runs nothing, and state
only advances when you or the agent move it. Full detail:
[guides/task-lifecycle.md](guides/task-lifecycle.md).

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
