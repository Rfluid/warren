---
task_id: 2026-06-21-002-implement-feed-of-briefs-read-only-agent-digests
last_updated: 2026-06-21T23:41:19Z
---

# Plan — Feed of Briefs (read-only agent digests)

## Approach
Third agent-output class beside Tasks (actionable) and Approvals (gated outward):
a **Feed** of **Briefs** — read-only digests the agent posts (analyses, recaps,
metrics summaries) for the human to read. Source-agnostic: the agent pulls data
via whatever workspace MCPs exist; warren only stores + surfaces the briefs.
Delete must work via UI, CLI, and MCP (explicit requirement).

`Brief { id, workspace, title, body, source, tags, read_at, created_at }`,
durable in SQLite `feed` table, git-synced as text (`state/feed.json`) — same
pattern as `tasks`. Posting a brief is internal/auto (never outward, never
gated), like `task_create`/`memory.write`.

Changes: 1) `warren-types` Brief; 2) `store.rs` feed table + CRUD + text sync;
3) `error.rs` BriefNotFound; 4) `engine.rs` create/list/get/mark_read/delete;
5) `warren-mcp` feed_post/list/get/delete; 6) CLI `warren feed`; 7) UI Feed tab.

## Success criteria
- `cargo test` green (workspace).
- Round-trip: MCP feed_post → CLI feed list → UI Feed tab → delete on each surface.
- Brief never enters the approval gate; `is_outward` untouched.
- Docs: `docs/engineering/feed.md`, `manuals/cli/feed.md`, data-model + roadmap.

## Risks
- UI `Pane::ALL` is a fixed-size array — bump arity (9 → 10).
- import/export text must stay in lock-step with the new table.
