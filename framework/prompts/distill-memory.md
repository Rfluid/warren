---
title: Distill memory
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs: []
owner: "@rfluid"
tags: [framework, prompt]
---

# Distill memory

Run periodically (e.g. monthly) or when memory feels noisy.

## Prompt

> Open an audit task: `bash framework/scripts/new-task.sh "distill memory"`.
>
> Read every file under `.agent/memory/{facts,patterns,lessons}/`. For each, identify:
>
> - **Duplicates** — entries saying the same thing. Pick the strongest, set `supersedes` on it pointing to the others' `id`s, and flip the others' `status` to `deprecated`.
> - **Outdated** — entries that conflict with current code. Verify against the codebase. If stale, mark `status: deprecated`. If fixable, write a new entry with the corrected content and supersede.
> - **Low-confidence stragglers** — `confidence: low` entries that haven't been corroborated by another task. Either upgrade them with evidence (link the corroborating task in `source_task` history) or mark `deprecated`.
> - **Wrong type** — facts that should be patterns, patterns that should be lessons, etc. Move the file and update `type`.
>
> Then regenerate `.agent/memory/INDEX.md` so it lists current (non-deprecated) entries grouped by type, with their one-line `title`.
>
> In `outcome.md` for the distillation task, log: how many entries reviewed, how many merged, how many deprecated, why.
