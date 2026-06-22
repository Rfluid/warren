---
task_id: 2026-06-21-002-implement-feed-of-briefs-read-only-agent-digests
---

# Steps

- Scoped the feature with the user: a **Feed** of **Briefs** — read-only agent
  digests (dashboard recaps, metrics summaries) the human reads. Source-agnostic
  (agent uses existing workspace MCPs); warren only stores + surfaces. Naming:
  Feed / Brief. Delete required on UI + CLI + MCP.
- Decided Brief is a NEW durable type, not a Task: append-only, only state is
  read/unread; Task's lifecycle + action queue would be the wrong fit.
- Mirrored the existing `Task` plumbing end to end (it was the cleanest template
  with full surface parity):
  - `warren-types`: `Brief { id, workspace, title, body, source, tags, read_at,
    created_at }`.
  - `store.rs`: `feed` table in SCHEMA; upsert/get/list/list_page(unread_only)/
    count/delete; export to `state/feed.json` + import; `row_to_brief`; `new_brief`.
  - `error.rs`: `BriefNotFound`.
  - `engine.rs`: create/list/list_page/get/set_brief_read/delete_brief.
  - `warren-mcp/tools.rs`: `feed_post`, `feed_list`, `feed_get`, `feed_delete`
    (auto-injected into global mode too).
  - `warren-cli`: `warren feed post|list|show|read|remove`.
  - `warren-ui`: `Pane::Feed` (bumped `Pane::ALL` 9→10), `render_feed`, unread
    badge, mark-read/unread toggle, two-step delete (mirrors Schedules), load in
    `reload()`.
- Verified: `cargo test --workspace` green; added `feed_brief_roundtrips_read_and_delete`
  engine test (post → unread filter → mark read → text export → delete). clippy clean.
  CLI smoke test: post/list/read/unread-filter/feed.json export/remove all correct.
- Gotcha: CLI delete verb is `remove` (clap derive of `Remove`), matching task/
  schedule/workflow — not `rm`. Kept consistent.
- Docs: design `docs/engineering/feed.md`; manual `manuals/cli/feed.md`; updated
  data-model, roadmap (Step 10), concepts, manuals/README, mcp.md tool table;
  refreshed touched frontmatter dates.
