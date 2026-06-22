---
task_id: 2026-06-21-002-implement-feed-of-briefs-read-only-agent-digests
result: shipped
ended: 2026-06-21
---

# Outcome

## Result
Shipped. The **Feed** of **Briefs** is a third agent-output class beside Tasks
(actionable) and Approvals (gated outward): read-only digests the agent posts for
the human to read. Full surface parity — CLI, UI, MCP — including delete on all
three. `cargo test --workspace` green (incl. new feed round-trip test); clippy
clean; CLI end-to-end smoke verified.

## What shipped
- `Brief` type (`warren-types`); `feed` SQLite table git-synced as text to
  `state/feed.json` (`store.rs`); engine CRUD + `set_brief_read` + delete.
- MCP: `feed_post` / `feed_list` / `feed_get` / `feed_delete` (internal/auto —
  never gated, `is_outward` untouched).
- CLI: `warren feed post|list|show|read|remove`.
- UI: `Pane::Feed` with unread badge, mark-read/unread, two-step delete.
- Docs: `docs/engineering/feed.md`, `manuals/cli/feed.md`; data-model, roadmap
  (Step 10), concepts, manuals/README, mcp.md updated.

## What was learned
- The existing `Task` plumbing is the canonical template for any new durable,
  git-synced, multi-surface record — every layer (type → store → engine → MCP →
  CLI → UI) has a 1:1 slot. See memory `feed-brief-third-output-class` and the
  `destructive-op-mcp-parity` pattern.
- `Pane::ALL` is a fixed-size array (`[Pane; N]`) — adding a tab means bumping N.

## Follow-ups
- Optional: brief expiry / archival; full-text search over briefs; cross-workspace
  feed (ties into the deferred cross-workspace dashboards on the roadmap).
- A schedule→workflow that posts a daily brief is now possible end to end; a
  worked example in `manuals/guides/scheduling.md` would help.
