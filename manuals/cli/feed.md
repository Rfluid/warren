---
title: "CLI: warren feed"
status: current
version: 0.1.0
last_updated: 2026-06-21
last_verified: 2026-06-21
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/engine.rs
owner: "@rfluid"
tags: [manuals, cli, feed]
---

# `warren feed`

The **Feed** — read-only briefs (digests) the agent posts for you to read:
metrics recaps, dashboard summaries, conversation digests. A brief carries no
action and never touches the approval gate; the only state it has is read /
unread. Design rationale: [`docs/engineering/feed.md`](../../docs/engineering/feed.md).

> A brief is something to **read**, not to do. For actionable items use
> [`warren task`](task.md); for anything that sends outward, the
> [approval queue](queue.md).

## `feed post <workspace> <title> <body>`

Post a brief. Usually the *agent* does this (via the `feed_post` MCP tool on a
schedule); the CLI is here for scripting and manual notes.

```bash
warren feed post work "Q2 dashboard recap" "Revenue +4% WoW; two deals stalled." \
    --tag sales --tag daily
```

| Flag | Default | Meaning |
|---|---|---|
| `--source <s>` | `human` | Where it came from (`human`, `agent`, `schedule:…`). |
| `--tag <s>` | none | Label for filtering; repeatable. |

## `feed list <workspace>`

Newest first, paginated. A `●` marks an unread brief.

```bash
warren feed list work
warren feed list work --unread --limit 20
# ● brief_01HX…   Q2 dashboard recap [sales,daily]
```

| Flag | Default | Meaning |
|---|---|---|
| `--unread` | off | Only briefs you haven't read yet. |
| `--limit <n>` | `50` | Max rows (`0` = no limit). |
| `--offset <n>` | `0` | Rows to skip. |

## `feed show <workspace> <id>`

Full brief as JSON (title, markdown body, source, tags, timestamps, read state).

## `feed read <workspace> <id> [--unread]`

Mark a brief read (default) or unread (`--unread`).

```bash
warren feed read work brief_01HX…            # read
warren feed read work brief_01HX… --unread   # back to unread
```

## `feed remove <workspace> <id>`

Permanently delete a brief. Irreversible.

```bash
warren feed remove work brief_01HX…
```

Reachable on every surface: the UI Feed pane (trash button → confirm) and the
MCP `feed_delete` tool.

## Where briefs live

In the workspace's SQLite store, serialized to `state/feed.json` on commit and
rebuilt on pull. Diffable and git-synced across devices.
