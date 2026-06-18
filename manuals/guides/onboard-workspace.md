---
title: "Guide: onboard a workspace"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/registry.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [manuals, guide, workspace, onboarding]
---

# Onboard a workspace (F1)

Goal: a registered, scaffolded, git-synced workspace with an agent and (optional)
remote — ready to bind sensors to.

## 1. Decide the boundary

A workspace is an isolation boundary — pick one per context you want kept
separate (work / personal / a specific project). Each gets its own folder,
remote, credential/subscription, sensors, and policy. Don't mix contexts in one
workspace; switching workspace is meant to switch *everything*.

## 2. Register + scaffold

```bash
warren workspace add work ~/warren/work \
    --name "Work" \
    --agent claude \
    --remote git@github.com:me/warren-work.git
```

Warren creates the folder if needed and lays down:

- `.agent/` — `memory/{facts,patterns,lessons}`, `audit/`, `context/`
- `AGENTS.md` / `AGENT.md` / `CLAUDE.md` — the agent contract entrypoints
- `state/` — git-synced text state; `.warren/` — rebuildable working DB
- `.gitignore` — keeps `.warren/`, the recall index, and `credentials/` out of git

Then it opens the SQLite store, exports initial text state, runs `git init`,
sets the remote (if given), and makes the first commit.

## 3. Choose the agent / credential

`--agent <id>` selects a registered agent backend (defaults to the seeded
`claude`). Per-workspace Claude subscriptions work by giving each workspace an
agent whose command points at an isolated config dir
(`CLAUDE_CONFIG_DIR=… claude`) — see
[../cli/run-and-tick.md](../cli/run-and-tick.md). (Live multi-subscription auth
is still being verified — roadmap Step 0.)

## 4. Verify

```bash
warren workspace list
warren workspace show work      # full record as JSON
```

## 5. Next

- **Bind sensors** so the agent has something to observe →
  [bind-sensors.md](bind-sensors.md). Until then it sees nothing.
- Create your first task → [../cli/task.md](../cli/task.md).

## Removing / moving

`warren workspace remove work` unregisters it but **leaves the folder on disk**
(history, state, audit intact). To move a workspace to another machine: clone
its remote, then `warren workspace add` pointing at the clone — `sync pull`
rebuilds the working DB from the committed text state.
