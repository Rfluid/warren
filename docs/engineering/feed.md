---
title: Warren — the Feed (read-only agent briefs)
status: current
version: 0.1.0
last_updated: 2026-07-07
last_verified: 2026-07-07
source_refs:
  - path: crates/warren-types/src/lib.rs
  - path: crates/warren-core/src/store.rs
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-mcp/src/tools.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-ui/src/app.rs
owner: "@rfluid"
tags: [docs, feed]
---

# The Feed — read-only agent briefs

## What it is

The **Feed** is a third agent-output class, beside the two warren already had:

| Class | The agent wants you to… | Gated? |
|---|---|---|
| **Task** | *do* something (actionable work) | per-task trust |
| **Approval** | let it *send* something outward | always |
| **Brief** (Feed) | *read* something | never |

A **Brief** is a digest the agent posts for the human to read — a metrics recap,
a dashboard summary, a digest of a conversation. It carries no action and never
touches the approval gate. The driving use case: *"every morning, analyze my
dashboard and give me a recap to read before standup."* A schedule runs the
agent; the agent gathers the material through whatever workspace MCP read tools
exist and posts a brief; the human reads the Feed.

```
schedule (daily 08:00) ─▶ agent (reads via workspace MCPs) ─▶ feed_post(brief) ─▶ Feed tab
```

## Why a new type and not a Task

A Task is actionable and has a lifecycle (`Open → InProgress → Done`). A recap is
neither: it is append-only and the only state it has is *read / unread*. Forcing
recaps into the task list pollutes the action queue and overloads the state
machine. So a Brief is its own durable record with its own surface.

## Data model

`Brief { id, workspace, title, body, source, tags, read_at, created_at }`
(`crates/warren-types/src/lib.rs`). `body` is markdown. `read_at` is `None` until
the human marks it read. Durable in the per-workspace SQLite `feed` table and
**git-synced as text** to `state/feed.json` — the same persistence rule as
`tasks` (see [data-model.md](data-model.md)).

## Why it is safe by construction

- **Posting a brief is internal work.** `feed_post` never produces an
  `ApprovalRequest`; `is_outward` is untouched. A brief cannot leave the machine.
- **Read-only consumption.** The Feed surfaces what the agent already gathered
  through scoped MCP read tools (the proxy gate is unchanged). Warren stores and
  shows; it does not fetch.
- **Per-workspace isolation.** Briefs live in the workspace store; the agent only
  ever sees its own workspace's feed.

## Surfaces (full parity)

- **MCP** (the agent): `feed_post`, `feed_edit` (partial update — title/body/
  source/tags, omitted fields untouched), `feed_list` (dedup against
  yesterday), `feed_get`, `feed_delete`.
- **CLI** (the human): `warren feed post|edit|list|show|read|remove`
  ([../../manuals/cli/feed.md](../../manuals/cli/feed.md)).
- **UI** (the human): a **Feed** pane — newest-first cards, an unread badge on
  the tab, an "+ New brief" form to post one by hand, an inline pencil-edit
  form (mirrors Workflows), a mark-read/unread toggle, and a two-step delete
  (mirrors Schedules).

Create, edit, and delete are all reachable on every surface by design — a
human can author and revise a brief directly, not just read what the agent
posted.

## What this is not (yet)

No automatic brief expiry, no full-text search over briefs, no cross-workspace
feed. The dashboard/source mechanism is deliberately out of scope: a brief's
material comes from the workspace's own MCP servers, so the Feed stays
source-agnostic.
