---
task_id: 2026-06-24-005-create-atomic-integration-lifecycle-commits
last_updated: 2026-06-24T20:11:09Z
---

# Plan

## Approach
- Inspect all staged, unstaged, and untracked changes and identify their originating task.
- Commit task 003's removal of the direct Docker surface first, then task 004's
  additive start/stop lifecycle support.
- Keep the unrelated Markdown table renderer and top-level untracked README out of
  the commits.
- Verify each committed tree and record the result in this audit task.

## Success criteria
- Each commit is coherent, dependency ordered, and has a Conventional Commit
  subject plus a useful body.
- The documented integration work is committed without staging unrelated files.
- The final worktree retains only the unrelated user changes and the completed
  audit record for this commit operation.

## Risks
- Task 003 and task 004 overlap in core, CLI, UI, docs, and memory-index files;
  staging must separate the removal baseline from the additive lifecycle feature.
- Existing untracked audit tasks are part of the documented work and must not be
  omitted accidentally.
