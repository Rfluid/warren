---
task_id: 2026-06-17-001-align-product-specs-to-user-flows
last_updated: 2026-06-17T14:43:10Z
---

# Plan — align product specs to user flows

## Approach
Refined the product via Q&A; authored `docs/user-flows.md` (10 flows, two-class
trust model, core objects). Several committed docs + types + invariants now
contradict the settled decisions. Reconcile all, then commit.

Settled decisions driving this:
- Two-class trust: outward comms always RequireHuman (draft→edit→send on wire);
  internal repo/file/task work auto by default, per-task toggle.
- Task replaces ProposedTask/todo; SQLite durable and git-synced **as text**
  (D1=b: serialize to diffable files, rebuild .db on pull).
- Git = sync transport: auto commit/push/pull (D2 cadence) + manual buttons;
  conflict halts + surfaces path (D3).
- Agent-agnostic `.agent/` workspace; UI/CLI/agent parity; cloud-split structural
  (v1 all-local).

Edits:
1. `docs/vision.md` — two-class trust; send-on-wire; git-sync; cloud-split.
2. `docs/data-model.md` — SQLite durable/git-synced-as-text; add Task + Draft.
3. `docs/architecture.md` — actuator classes, always-gated outward, sync engine,
   location-agnostic boundary.
4. `docs/open-questions.md` — D1/D2/D3 resolved.
5. `.agent/context/conventions.md` — fix invariants #2 (trust) and #3 (SQLite).
6. `crates/warren-types/src/lib.rs` — ProposedTask→Task w/ state; doc comments.

## Success criteria
- No doc/comment still asserts global RequireHuman default or ephemeral SQLite.
- Types compile (`cargo check`).
- Frontmatter `last_verified` refreshed on touched docs.
- Committed on branch `specs/user-flows`.

## Risks
- Renaming `ProposedTask` may ripple into warren-core skeleton — grep first.
