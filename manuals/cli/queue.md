---
title: "CLI: warren queue"
status: current
version: 0.1.0
last_updated: 2026-06-24
last_verified: 2026-06-24
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/approval.rs
  - path: crates/warren-core/src/actuators.rs
owner: "@rfluid"
tags: [manuals, cli, queue, approval]
---

# `warren queue`

The approval queue — the **safety core** (flow F4). Every side effect the agent
wants becomes a proposal; the policy decides whether it auto-fires, queues for
you, or is forbidden.

## The decision rule

| Actuator class | Examples | Decision |
|---|---|---|
| **Outward** (`*.send`, `jira.comment`, `jira.transition`, `email.send`) | `whatsapp.send`, `discord.send` | **Always queue** for human approval. Never auto. |
| **Internal** | `git.commit`, `task.create`, `task.update`, `memory.write` | **Auto** by default; queues if the task is a checkpoint. |

Outward sends can **never** be set to auto — enforced in the engine and covered
by tests. This is the invariant the whole product rests on.

## `queue propose <workspace> <actuator>`

Push a proposal through the gate (mainly for scripting/testing — normally the
agent proposes).

```bash
# Outward: queues, carries the editable draft.
warren queue propose work whatsapp.send \
    --payload '{"to":"boss"}' --draft "Hi boss, on it." --reason "reply to msg 42"

# Internal: auto-fires immediately.
warren queue propose work git.commit --payload '{"message":"feat: change"}'
```

| Flag | Meaning |
|---|---|
| `--payload <json>` | Actuator payload (default `{}`). |
| `--draft <s>` | Editable draft text (outward sends). |
| `--reason <s>` | Rationale attached to the request. |

Outcomes printed: `auto-fired …`, `queued … as <id>`, or `forbidden by policy`.

### Payload shapes

| Actuator | Payload keys |
|---|---|
| `git.commit` | `message` (optional) |
| `task.create` | `title` (required), `detail`, `source` |
| `task.update` | `id` (required), `state`, `title`, `detail` |
| `memory.write` | `path` (required, relative under `.agent/memory/`), `content` |
| `*.send` (outward) | `to`, `body` (the `--draft` overrides `body`) |

## `queue list <workspace> [--all]`

Pending requests by default (newest first, paginated); `--all` includes resolved
ones.

```bash
warren queue list work
warren queue list work --all --limit 20 --offset 0
# apr_01HX…     whatsapp.send    Pending    Hi boss, on it.
# [1-20 of 41] — next: --offset 20
```

| Flag | Default | Meaning |
|---|---|---|
| `--all` | off | Include resolved (not just pending). |
| `--limit <n>` | `50` | Max rows (`0` = no limit). |
| `--offset <n>` | `0` | Rows to skip. |

Columns: id, actuator, state, draft. A `[from-to of total]` footer prints when
the page doesn't cover the full set.

## `queue show <workspace> <id>`

Full request as JSON (actuator, payload, draft, reason, state, source).

## `queue edit <workspace> <id> [--draft <s>] [--payload <json>] [--reason <s>]`

Revise a **pending** request in place — replace its draft, payload, and/or
reason. Omitted flags leave that field untouched. The request stays pending;
this is **not** an approve and sends nothing. The actuator and state are not
editable (changing the actuator would change the trust class).

```bash
warren queue edit work apr_01HX… --draft "Hi boss, revised wording." --reason "tightened tone"
```

Editing while pending is allowed from the agent (MCP `queue_edit`) too, since it
never bypasses the human gate — unlike approve/reject, which stay human-only.

## `queue approve <workspace> <id> [--draft <s>]`

Approve a pending request → fires the actuator. For outward sends, `--draft`
replaces the text **at approve time** — this is your edit-the-exact-words step.

```bash
warren queue approve work apr_01HX… --draft "Hi boss, handled it."
```

For v1 the "wire" for outward sends is a local, git-tracked
`state/outbox.jsonl`; real Discord/WhatsApp adapters slot in later without
changing the gate.

## `queue reject <workspace> <id>`

Reject a pending request → it vanishes.

```bash
warren queue reject work apr_01HX…
```

Every fired actuator is logged to the workspace audit trail (flow F9).

Walkthrough: [../guides/approval-workflow.md](../guides/approval-workflow.md).
