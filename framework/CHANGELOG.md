# Framework changelog

All notable changes to the framework. Bump `VERSION` and append an entry on every change. Follows [semver](https://semver.org/).

## [0.1.1] - 2026-05-06

`doc-staleness.py`: generalize the templates-skip rule from `/framework/templates/` to `/templates/` (substring match). Skill-internal `templates/` subfolders are now exempt from required-frontmatter validation, so skills can ship structured templates without filling in fake `status`/`last_verified` values. Backward compatible — strictly relaxes the validator.

## [0.1.0] - 2026-05-06

Initial scaffold.

- `.agent/` workspace layout: skills, workflows, prompts, context, memory, audit
- Doc frontmatter schema with `last_verified` + `source_refs` for drift detection
- Task lifecycle: open → plan → execute → close, recorded under `audit/tasks/YYYY/MM/<id>/`
- Memory: one-file-per-entry across `facts/`, `patterns/`, `lessons/`
- `install.sh`: bootstraps `.agent/` in target repo, symlinks `.agent/skills/` into `.claude/skills/`
- `upgrade.sh`: stub for applying framework version deltas
- Templates for docs, skills, workflows, tasks, memory entries, root entrypoints
- Scripts: `new-task.sh`, `new-skill.sh`, `audit-index.sh`, `doc-staleness.py`
- Prompts: `bootstrap-agent`, `seed-context`, `distill-memory`
- Spec: `docs/spec.md`, `docs/task-lifecycle.md`, `docs/frontmatter.md`, `docs/updating-the-framework.md`
- `framework/AGENTS.md` for agents modifying the framework itself
