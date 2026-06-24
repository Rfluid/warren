---
task_id: 2026-06-24-005-create-atomic-integration-lifecycle-commits
---

# Steps

1. Loaded the mandatory repository context, memory index, task-lifecycle spec, and
   the requested atomic-commit prompt. RTK is required for shell commands.
2. Inspected the full worktree. Existing audit tasks identify two related change
   sets: 003 removes the raw compose-path Docker surface, and 004 adds soft
   integration start/stop lifecycle support with UI button feedback.
3. Identified two unrelated user-owned changes: the untracked top-level `README.md`
   and Markdown table-rendering edits under `crates/warren-ui/src/app/markdown.rs`.
   They will remain unstaged.
4. Kept tasks 003 and 004 in one atomic cross-surface commit. Their CLI, engine,
   UI-state, UI-view, documentation, and memory changes overlap; splitting them
   would make the intermediate public lifecycle documentation and controls
   inconsistent. The combined result is one coherent migration to integration-only
   lifecycle management with soft `start`/`stop` support.
5. Validated the staged result with `cargo check --workspace` and `cargo test -p
   warren-core integration` (5 passed). Formatted `app.rs` with Rust 2021. A
   workspace-wide format check remains blocked by the intentionally untouched
   Markdown-table renderer change.
6. Committed the coherent migration as `22e475c feat(integrations): centralize
   bridge lifecycle controls`. Post-commit status confirms only the unrelated
   Markdown renderer, top-level README, and this audit task remain.
