---
title: Framework spec
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs:
  - path: framework/VERSION
owner: "@rfluid"
tags: [framework, spec]
---

# Framework spec

The contract between the framework and any agent or human using it. If you're an agent and behavior seems ambiguous, this document is the source of truth — read it, and if it doesn't answer, raise a question rather than improvising.

## Directories

| Path | Purpose | Cardinality |
|---|---|---|
| `.agent/skills/<name>/` | Skill bundle (`SKILL.md` + optional `templates/` + assets) | many |
| `.agent/workflows/<name>.md` | Multi-step playbook | many |
| `.agent/prompts/<name>.md` | Reusable prompt snippet | many |
| `.agent/context/*.md` | Cross-cutting facts (team, glossary, repos, conventions) | several |
| `.agent/memory/{facts,patterns,lessons}/<id>.md` | Distilled learnings, one per file | many |
| `.agent/audit/tasks/YYYY/MM/<id>/` | Per-task record (task, plan, steps, outcome, artifacts/) | many |
| `.agent/memory/INDEX.md`, `.agent/audit/INDEX.md` | Generated indexes | one each |
| `framework/VERSION`, `CHANGELOG.md` | Version state | one each |
| `framework/templates/` | Frontmatter blueprints | many |
| `framework/scripts/` | Runtime tooling | many |
| `framework/prompts/` | Setup / distillation prompts | many |
| `framework/docs/` | This spec, lifecycle, frontmatter, update guide | several |
| `framework/migrations/` | Per-version upgrade scripts | many (over time) |

## Doc frontmatter (required)

See [`frontmatter.md`](frontmatter.md). Required fields: `title`, `status`, `last_updated`, `last_verified`. `source_refs` required when the doc describes specific code.

## Task lifecycle

See [`task-lifecycle.md`](task-lifecycle.md). Every non-trivial task opens an audit folder, follows plan/execute/close, and produces a memory entry if anything novel was learned.

## Memory

- One file per entry. `id` is a kebab-case slug; filename is `<id>.md`.
- `type` is one of: `fact`, `pattern`, `lesson`. Filed under the matching subfolder.
- `source_task` is required: every memory entry must trace back to the audit task that produced it.
- `supersedes` may point to an older entry's `id`. The older entry's `status` becomes `deprecated`.
- After distillation runs (see `framework/prompts/distill-memory.md`), `INDEX.md` is regenerated.

## Skills

- Each skill is a directory `<name>/` with `SKILL.md` (frontmatter required) and optional asset files.
- The `description` frontmatter field is what Claude Code uses to decide when to load the skill — be specific.
- `install.sh` symlinks `.agent/skills/` → `.claude/skills/` so they auto-load.

## Versioning

- Framework follows [semver](https://semver.org/). `framework/VERSION` is canonical.
- Bump on every change. Append `CHANGELOG.md`.
- Breaking changes require a migration script under `framework/migrations/<from>-to-<to>.sh`, wired into `upgrade.sh`.

## Invariants

These cannot break without a major version bump:

1. Doc frontmatter requires `last_verified` and (when applicable) `source_refs`
2. Audit task ids are sortable: `YYYY-MM-DD-NNN-<slug>` inside `tasks/YYYY/MM/`
3. Memory entries are one-per-file
4. `install.sh` is idempotent
5. `.agent/` (instance, user data) and `framework/` (tool, source) are separate directories

## Scripts

| Script | Purpose | Notes |
|---|---|---|
| `scripts/new-task.sh "<title>"` | Scaffold a new audit task | Reads `AGENT` env var for the agent id |
| `scripts/new-skill.sh <name>` | Scaffold a new skill | |
| `scripts/audit-index.sh` | Regenerate `.agent/audit/INDEX.md` | Idempotent |
| `scripts/doc-staleness.py [root]` | Detect doc drift | Uses git history vs. `sha_at_verify` |
| `install.sh <target>` | Install framework into target repo | Idempotent; non-clobbering |
| `upgrade.sh <target>` | Upgrade existing install | Runs migrations |
