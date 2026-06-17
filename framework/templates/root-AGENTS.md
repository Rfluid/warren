---
title: Repo entrypoint for agents
status: current
version: 0.1.0
last_updated: YYYY-MM-DD
last_verified: YYYY-MM-DD
source_refs:
  - path: framework/VERSION
owner: "@<handle>"
tags: [entrypoint]
---

# AGENTS.md

This repo uses a multi-agent framework with persistent memory, audit trails, and tracked documentation. **Read this before doing anything else.**

## Layout

- `.agent/` — this repo's instance: skills, memory, audit, context, workflows, prompts
- `framework/` — the framework itself (templates, scripts, prompts, spec, install/upgrade)
- `CLAUDE.md`, `AGENT.md`, `AGENTS.md` — entrypoints (last is canonical; the other two redirect)

## Before you start a task

1. Read `.agent/context/` — at minimum `repos.md` and `conventions.md`
2. Read `.agent/memory/INDEX.md` — facts, patterns, lessons relevant to the task
3. Skim `.agent/skills/` for anything that fits

## The task lifecycle (mandatory for non-trivial work)

1. **Open** — `bash framework/scripts/new-task.sh "<short title>"` creates `.agent/audit/tasks/YYYY/MM/<id>/`
2. **Plan** — write `plan.md` (approach + success criteria)
3. **Execute** — append decisions, dead ends, key actions to `steps.md` as you go
4. **Close** — write `outcome.md`; refresh `last_verified` on docs you touched; write memory entries for anything novel

Full spec: `framework/docs/task-lifecycle.md`.

## Documentation discipline

Every doc has YAML frontmatter with `last_verified` and (when applicable) `source_refs`. When you touch code referenced in a doc, refresh those fields. Run `framework/scripts/doc-staleness.py` to find drift.

Schema: `framework/docs/frontmatter.md`.

## Memory

After a task, ask: did I learn something a future agent would benefit from? If yes, add ONE file under `.agent/memory/{facts,patterns,lessons}/` using `framework/templates/memory.md`. Backlink to the originating audit task via `source_task`.

## Skills

Skills in `.agent/skills/<name>/SKILL.md` are vendor-neutral but auto-discovered by Claude Code via the `.claude/skills/` symlink that `framework/install.sh` sets up.

Create a new one: `bash framework/scripts/new-skill.sh <name>`.

## Updating the framework itself

If you change anything under `framework/`, follow `framework/AGENTS.md`.
