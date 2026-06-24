---
task_id: 2026-06-24-001-agent-edit-queued-approval
---

# Steps

1. Mapped the approval queue (Explore): `ApprovalRequest` in
   `warren-types/src/lib.rs:726`; gate in `warren-core/src/approval.rs`
   (`decide`/`propose`/`approve`/`reject`); no edit existed. Surfaces: Engine →
   CLI `queue` → MCP tools → UI Approvals pane.
2. Decided edit must keep state Pending and forbid actuator/state changes so it
   is not a gate bypass — this is what makes MCP exposure safe (invariant 2).
3. Core: added `approval::edit(store, id, draft, payload, reason)` — Pending
   guard, replaces only provided fields, upserts. Added 3 unit tests.
4. Engine: `Engine::edit_approval` wrapper.
5. CLI: `QueueCmd::Edit { workspace, id, --draft --payload --reason }` + handler
   (parses `--payload` as JSON).
6. MCP: `queue_edit` tool def + handler (`opt_str` for draft/reason, raw value
   for payload). Description states it stays pending / is not an approve.
7. UI: `AppState::save_draft_edit` + a "Save" button in the draft editor row
   (persist edit without sending).
8. Docs: refreshed `manuals/cli/queue.md` and `manuals/mcp.md` (new command/tool
   + the "agent may edit, still no approve/reject" note); bumped `last_verified`.
9. `cargo test` → 48 passed; `cargo clippy --all-targets` → clean.
