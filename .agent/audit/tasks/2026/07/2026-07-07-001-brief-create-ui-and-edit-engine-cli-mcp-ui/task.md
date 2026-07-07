---
id: 2026-07-07-001-brief-create-ui-and-edit-engine-cli-mcp-ui
title: brief create UI and edit engine/cli/mcp/ui
status: done
agent: claude-sonnet-5
started: 2026-07-07T13:09:51Z
ended: 2026-07-07T13:45:00Z
inputs: []
outputs: []
related_skills: []
followups: []
tags: []
---

# Task: brief create UI and edit engine/cli/mcp/ui

## Request
"We want to be able to create briefs manually via UI/CLI, edit briefs via UI/CLI/MCP."

## Context loaded
- Brief = Feed's payload type (`crates/warren-types/src/feed.rs`), full CRUD except: no UI create form, no edit anywhere.
- CLI `feed post` (create) already exists; store `upsert_brief` is already an upsert.
- Patterns reused: `approval::edit` for partial-update shape, `tasks.rs`/`workflows.rs` UI create/edit-in-place forms, `QueueCmd::Edit`/`queue_edit` MCP tool for CLI/MCP edit shape.
