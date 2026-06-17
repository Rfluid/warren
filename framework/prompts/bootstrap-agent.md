---
title: Bootstrap agent
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs: []
owner: "@rfluid"
tags: [framework, prompt]
---

# Bootstrap agent

The first prompt to give an agent dropped into a fresh install. Use this verbatim or adapt.

## Prompt

> You're working in a repo that uses the agent framework documented at `AGENTS.md` (root). Before doing anything else:
>
> 1. Read `AGENTS.md` (root)
> 2. Read `framework/docs/spec.md`, `framework/docs/task-lifecycle.md`, `framework/docs/frontmatter.md`
> 3. Skim every file under `.agent/context/`
> 4. Skim `.agent/memory/INDEX.md` (and follow any links that look relevant)
>
> Confirm you understand:
> - The task lifecycle (open audit task → plan → execute with running steps log → close with outcome + memory + doc updates)
> - The doc metadata rules (every doc has frontmatter; touching code in `source_refs` requires bumping `last_verified` and `sha_at_verify`)
> - Where memory goes (`.agent/memory/{facts,patterns,lessons}/`, one file per entry, must backlink `source_task`)
>
> Once you've read everything, ask the user what to work on. For any non-trivial task, follow the lifecycle.
