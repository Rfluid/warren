---
title: Task lifecycle
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs:
  - path: framework/scripts/new-task.sh
  - path: framework/scripts/audit-index.sh
owner: "@rfluid"
tags: [framework, spec]
---

# Task lifecycle

Mandatory for any non-trivial task. "Non-trivial" = anything taking more than a few tool calls, or producing real artifacts (code change, doc change, decision).

## 1. Read

Before doing anything:

- `.agent/context/` — relevant cross-cutting facts (start with `repos.md`, `conventions.md`)
- `.agent/memory/INDEX.md` — facts/patterns/lessons; load by tags relevant to the task
- Skills under `.agent/skills/` that match the task description

## 2. Open

```bash
bash framework/scripts/new-task.sh "short task title"
```

This creates `.agent/audit/tasks/YYYY/MM/<id>/` with `task.md`, `plan.md`, `steps.md`, `outcome.md`, `artifacts/`. The id is `YYYY-MM-DD-NNN-<slug>`. `task.md` gets frontmatter pre-filled (agent, model id, started_at).

Set `AGENT` env var before running so the script records who you are:
```bash
AGENT=claude-opus-4-7 bash framework/scripts/new-task.sh "..."
```

Then fill in `task.md`'s `Request` and `Context loaded` sections.

## 3. Plan

Write `plan.md`. Bullets, not prose. State:

- The approach
- Success criteria (how you'll know you're done)
- Known risks

If the user has not explicitly approved the approach, present it before executing.

## 4. Execute

Append to `steps.md` as you work — chronological. Capture:

- **Decisions** (and why, briefly)
- **Dead ends** (what you tried, why you abandoned it)
- **Key tool calls / commands** (not every one — the narrative an auditor needs)

Don't dump every tool call. Capture the story.

Put generated files (diffs, screenshots, derived data) under `artifacts/`.

## 5. Close

In order:

1. **`outcome.md`**: result (pass/fail), what shipped, what was learned, follow-ups
2. **Doc updates**: for every doc whose `source_refs` you touched, refresh `last_verified` and (when changing content) `last_updated` and `sha_at_verify`
3. **Memory**: for anything novel, write a single file under `.agent/memory/{facts,patterns,lessons}/<id>.md` using `framework/templates/memory.md`. Set `source_task: <this task id>`.
4. **`task.md` frontmatter**: `status: completed` (or `failed`/`abandoned`), `ended: <ISO>`. Update `outputs:` with paths/PRs touched.
5. **Indexes**: `bash framework/scripts/audit-index.sh` regenerates `.agent/audit/INDEX.md`. Memory INDEX is updated by hand (one line under the appropriate section) until distillation runs.

## When to skip

| Situation | Skip the audit? | Skip the memory? |
|---|---|---|
| Trivial typo / one-liner fix | yes | yes |
| Read-only investigation, no artifact | yes | only if nothing learned |
| Doc edit that's purely cosmetic | yes | yes |
| Anything else | no | no (if you learned anything) |

When skipping, you still owe doc `last_verified` updates if you touched code referenced in any doc.

## Failure modes

- **Forgetting to close**: `task.md` left in `status: in_progress` after the work is done. The audit-index script flags these.
- **Memory bloat**: writing memory for non-novel things. Rule of thumb: would another agent benefit, six months from now, by reading this? If no, don't write it.
- **Doc drift**: changing code that a doc describes without bumping `last_verified`. The drift checker catches this if `source_refs[].sha_at_verify` is set.
