---
task_id: 2026-06-17-001-align-product-specs-to-user-flows
---

# Steps

- Refined product via multi-round Q&A. Authored `docs/user-flows.md` (10 flows,
  two-class trust model, core objects, cloud-split, reconciliation list).
- Confirmed model with user; greenlit reconciling all committed docs + types.
- Greped `ProposedTask` — single definition site, safe to rename.
- Edited types: persistence doc-comment; two-class `ApprovalPolicy` doc;
  `ProposedTask` → `Task` + new `TaskState` enum. `cargo check` clean.
- Edited docs: vision (constraints 2/4, +7/8, scope), data-model (full
  persistence rewrite + Task/Draft), architecture (actuator classes, sync
  engine, location-agnostic boundary), open-questions (D1/D2/D3 + Q6 resolved),
  README index.
- Edited `.agent`: conventions invariants 2/3, glossary, repos, and the
  architecture-invariants memory pattern.
- Re-scanned for stale claims; fixed leftover README description. Staleness
  "drift" warnings are all "not in git history" (repo has no commits yet) —
  expected pre-first-commit, not real drift.
