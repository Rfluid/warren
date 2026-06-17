---
title: Framework README
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs:
  - path: framework/VERSION
owner: "@rfluid"
tags: [framework]
---

# framework/

The portable agent framework. Self-contained — copy this folder + run `install.sh` in any target repo.

## What you get

A target repo gets:

- `.agent/` workspace (skills, memory, audit, context, workflows, prompts) with empty INDEXes
- `framework/` itself, copied in (target carries its own copy and can upgrade independently)
- `CLAUDE.md`, `AGENT.md` (symlink), `AGENTS.md` if missing
- `.claude/skills` → `.agent/skills` symlink so Claude Code auto-discovers skills

## Install in a new repo

```bash
# from the source repo (this one)
./framework/install.sh /path/to/target-repo
```

Idempotent — re-running won't clobber existing `.agent/` content.

## Upgrade an existing install

```bash
./framework/upgrade.sh /path/to/target-repo
```

Version-aware. Migrations live in `framework/migrations/`.

## Layout

| Path | Purpose |
|---|---|
| `VERSION` | semver, bump on every change |
| `CHANGELOG.md` | what changed, why |
| `install.sh`, `upgrade.sh` | bootstrap |
| `templates/` | frontmatter blueprints (docs, skills, workflows, tasks, memory, root entrypoints) |
| `prompts/` | agent prompts: `bootstrap-agent`, `seed-context`, `distill-memory` |
| `scripts/` | runtime tooling: `new-task.sh`, `new-skill.sh`, `audit-index.sh`, `doc-staleness.py` |
| `docs/` | framework spec |
| `migrations/` | per-version upgrade scripts |
| `AGENTS.md` | agent-facing guide for *modifying* this framework |

## Modifying the framework

See [`AGENTS.md`](AGENTS.md) and [`docs/updating-the-framework.md`](docs/updating-the-framework.md).
