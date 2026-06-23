---
task_id: 2026-06-23-001-commit-current-ui-changes
---

# Steps

- Loaded RTK instructions, commit prompt, repo context/conventions, and memory
  index before modifying the worktree.
- Inspected `git status --short`, unstaged diff/stat, cached diff/stat, and the
  untracked `crates/warren-ui/src/app/markdown.rs`.
- Determined the existing product change is one atomic UI/docs slice: add a
  CommonMark renderer for selectable prose, wire it into Tasks/Feed/Workflows,
  and refresh the selectable-text engineering doc.
- Ran `cargo fmt --all --check`, saw rustfmt-only layout differences, then ran
  `cargo fmt --all`.
- Re-ran `cargo fmt --all --check` and
  `cargo check -p warren-ui --features desktop`; both passed.
- Ran `framework/scripts/doc-staleness.py`; it reported broad pre-existing
  source_ref drift plus the expected new-file warning before the renderer was
  committed.
- Created product commit `296e129966b48881ee5221157b9bd1b228d790e5`
  (`feat(ui): render selectable markdown prose`).
