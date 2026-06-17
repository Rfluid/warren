---
title: Frontmatter schema
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs:
  - path: framework/scripts/doc-staleness.py
owner: "@rfluid"
tags: [framework, spec]
---

# Frontmatter schema

Every doc, skill, workflow, memory entry, and audit task carries YAML frontmatter. The drift checker (`framework/scripts/doc-staleness.py`) parses it and reports problems.

## Common fields (all docs)

```yaml
---
title: <human title>
status: current | draft | stale | deprecated
version: <semver>            # optional but recommended
last_updated: YYYY-MM-DD     # date the content was last edited
last_verified: YYYY-MM-DD    # date a human/agent confirmed it matches reality
source_refs:                  # files this doc describes — used for drift detection
  - path: <relative-path>
    sha_at_verify: <git-sha>  # commit sha of `path` at last verify; recommended
owner: "@<handle>"
tags: [<tag>, ...]
---
```

`last_updated` vs. `last_verified`:
- `last_updated` = when the *content* changed
- `last_verified` = when someone confirmed it still matches reality (the more important one)

A doc you didn't edit but did re-confirm against current code: bump `last_verified` only.

## Memory entry extra fields

```yaml
type: fact | pattern | lesson
discovered: YYYY-MM-DD
source_task: <task id>        # backlink to audit/tasks/.../, required
confidence: high | medium | low
supersedes: <id>              # optional, kebab-case id of older entry being replaced
```

When you supersede, also flip the older entry's `status: deprecated`.

## Audit task extra fields

```yaml
id: <YYYY-MM-DD-NNN-slug>
agent: <model id, e.g. claude-opus-4-7>
status: in_progress | completed | failed | abandoned
started: YYYY-MM-DDTHH:MM:SSZ
ended: YYYY-MM-DDTHH:MM:SSZ
inputs: [<file/path or context source>, ...]
outputs: [<file/path modified, PR url, etc.>, ...]
related_skills: [<skill name>, ...]
followups: [<short description>, ...]
```

## Skill extra fields

```yaml
name: <kebab-case>
description: <one-line, used by Claude Code to gate loading; be specific>
```

## Drift detection

`framework/scripts/doc-staleness.py` walks all `*.md`, parses frontmatter, and for each `source_refs[].path`:

1. Looks up the latest commit touching that path
2. Compares to `sha_at_verify`
3. Reports drift (missing sha, sha changed, path no longer in git)

It also flags missing required frontmatter fields on docs under `.agent/` and `framework/docs/`.
