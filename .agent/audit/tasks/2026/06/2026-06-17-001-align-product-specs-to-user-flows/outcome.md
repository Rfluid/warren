---
task_id: 2026-06-17-001-align-product-specs-to-user-flows
result: success
ended: 2026-06-17
---

# Outcome

## Result
success — product model pinned in `docs/user-flows.md`; all committed docs,
types, conventions, and memory reconciled to it. Types compile.

## What shipped
- New `docs/user-flows.md` — the product source of truth (surfaces, core
  objects, two-class trust model, F1–F10, cloud-split).
- vision / architecture / data-model / open-questions / README reconciled.
- conventions / glossary / repos / architecture-invariants memory reconciled.
- `warren-types`: `ProposedTask`→`Task`+`TaskState`; two-class approval doc;
  durable-text persistence doc.
- New memory: `warren-product-model`.

## What was learned
- Two product reversals vs the bootstrap docs: (1) trust is two-class, not a
  global `RequireHuman` default; (2) SQLite is durable + git-synced as text,
  not ephemeral. Both rippled into invariants and types.

## Follow-ups
- Roadmap doesn't yet have a step for the git sync engine (commit/push/pull +
  text serialization + conflict surfacing) or the location-agnostic API
  boundary. Consider inserting before/around Step 1.
- `ProposedTask`→`Task` rename: when warren-core gains logic, ensure runner/
  scheduler write `Task` with `TaskState`.
