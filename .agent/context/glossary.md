---
title: Glossary
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-types/src/lib.rs
owner: "@rfluid"
tags: [context, glossary]
---

# Glossary

- **Workspace** — isolation boundary. Own config, permitted sensors, approval
  policy, Claude credential/subscription, and git remotes. Splits work /
  personal / projects.
- **Sensor** — pull-only adapter that observes a comms source (Discord,
  WhatsApp, Jira) scoped to a workspace binding. Never acts.
- **Actuator** — performs a side effect (git commit, send message, restart
  compose). Always gated by the approval queue.
- **Brain** — a Claude agent run for a task; reads sensor output, proposes
  actuator calls and tasks.
- **Approval queue / gate** — where every desired actuator call lands as an
  `ApprovalRequest` and waits for the policy decision (Auto / RequireHuman /
  Forbid). The safety core.
- **Task** — a unit of work in a workspace's task list, with state
  (`Open`/`InProgress`/`Done`/`Dropped`); born from a message, the human, or the
  agent. Replaces the old "proposed task".
- **Draft** — an outward message the brain composed; the human edits it, then
  approves to send on the wire.
- **Bridge** — a docker-composed integration for an unofficial API (e.g. WhatsApp),
  supervised (up/down/restart + health) by `warren-core`.
- **Git-as-sync** — durable state lives in SQLite and is committed **as text**;
  git is the transport that syncs workspaces across devices. Only the memory
  recall index is ephemeral.
