---
title: "Guide: the approval workflow"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/approval.rs
  - path: crates/warren-core/src/actuators.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [manuals, guide, approval, safety]
---

# The approval workflow (F4, F10)

Goal: understand and operate the safety gate — the part of Warren that keeps an
agent from acting outward on its own.

## The mental model

The agent never acts directly. It **proposes** an actuator call; the policy
**decides**:

```
agent proposes ─▶ decide ─┬─ Auto      → fires immediately   (internal work)
                          ├─ Pending   → waits in the queue   (you approve)
                          └─ Forbidden → refused by policy
```

Two classes, two defaults:

- **Outward comms** — `whatsapp.send`, `discord.send`, anything `*.send`, plus
  `jira.comment` / `jira.transition` / `email.send` → **always Pending**. The
  agent writes a **draft**; you edit the exact text; on approve, Warren sends it
  on the wire. This is a hard invariant — it can never be Auto.
- **Internal work** — `git.commit`, `task.create`, `task.update`,
  `memory.write` → **Auto** by default. Flip a task to a checkpoint to make its
  internal actions queue too (per-task trust, F10).

## Operate it (outward send, end to end)

```bash
# 1. A proposal lands (normally from the agent; shown here via the CLI):
warren queue propose work whatsapp.send \
    --payload '{"to":"boss"}' --draft "Hi boss, on it." --reason "reply to msg 42"

# 2. Review what's waiting:
warren queue list work
warren queue show work apr_01HX…       # see payload, draft, reason

# 3. Edit the exact words and approve → sends on the wire:
warren queue approve work apr_01HX… --draft "Hi boss, handled it."

# …or reject — it vanishes:
warren queue reject work apr_01HX…
```

In the desktop UI this is the **Approvals** pane: edit the draft inline, then
approve or reject ([../ui/desktop.md](../ui/desktop.md)).

> v1 "wire": outward sends append to a local, git-tracked `state/outbox.jsonl`.
> Real network adapters slot in later **without changing the gate**.

## Internal work auto-fires

```bash
warren queue propose work git.commit --payload '{"message":"feat: change"}'
# → auto-fired (no gate)
```

To make a specific task's internal actions gate, set it to a checkpoint:

```bash
warren task trust work tsk_01HX… --checkpoint    # … --auto to revert
```

## Audit

Every fired actuator (and every agent run) is logged to the workspace audit
trail under `.agent/audit/`, git-synced (F9). That's your record of exactly what
Warren did and why.

## The invariant, restated

A hallucinating or compromised agent still cannot send anything outward without
your edit-and-approve. The gate is the product. Outward → silent send is not a
toggle that exists.
