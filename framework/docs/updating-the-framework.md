---
title: Updating the framework
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs:
  - path: framework/VERSION
  - path: framework/CHANGELOG.md
  - path: framework/upgrade.sh
owner: "@rfluid"
tags: [framework, spec]
---

# Updating the framework

See also [`framework/AGENTS.md`](../AGENTS.md) for the agent-facing version.

## When you change something

Framework changes are tasks. Open an audit task and follow the lifecycle, plus these extras:

1. **Make the edit** under `framework/`
2. **Test** — run the affected script in a clean target dir, or run `install.sh` against a scratch repo:
   ```bash
   mkdir /tmp/scratch && cd /tmp/scratch && git init
   /path/to/this/repo/framework/install.sh .
   ```
3. **Bump `framework/VERSION`**:
   - **patch** (0.1.0 → 0.1.1): bug, wording, doc-only changes
   - **minor** (0.1.0 → 0.2.0): new feature, backward-compatible
   - **major** (0.1.0 → 1.0.0): breaking — existing installs need migration
4. **Append `framework/CHANGELOG.md`** with a dated entry under a new version heading
5. **Update `framework/docs/spec.md`** if user-visible behavior changed
6. **For breaking changes**: add `framework/migrations/<from>-to-<to>.sh` that mutates an existing install in place, and call it from `upgrade.sh`

## Adding new artifacts

| Adding | Path | Reference from |
|---|---|---|
| Template | `framework/templates/<name>.md` | `docs/spec.md` |
| Script | `framework/scripts/<name>.{sh,py}` | `README.md`, `docs/spec.md` |
| Prompt | `framework/prompts/<name>.md` | `README.md` |
| Doc convention | `docs/spec.md` | root `AGENTS.md` if user-facing |
| Migration | `migrations/<from>-to-<to>.sh` | `upgrade.sh` |

## Migrations

A migration is a bash script that mutates an installed `.agent/`/`framework/` from version A to version B. It must be:

- **Idempotent**: re-running on an already-migrated install is a no-op
- **Safe**: never destroy user data (`.agent/` content is sacred)
- **Verifiable**: prints what it changed

Sketch:

```bash
#!/usr/bin/env bash
# migrations/0.1.0-to-0.2.0.sh
set -euo pipefail
TARGET="$1"

# Example: rename a frontmatter field across all docs
find "$TARGET/.agent" -name '*.md' -print0 | \
  xargs -0 sed -i 's/^old_field:/new_field:/'

echo "Migrated $TARGET from 0.1.0 to 0.2.0"
```

Wire it into `upgrade.sh` by checking `current` vs `latest` and chaining migrations in order.

## Invariants — must not break without major bump

1. Doc frontmatter requires `last_verified` and (when applicable) `source_refs`
2. Audit task ids are sortable: `YYYY-MM-DD-NNN-<slug>` inside `tasks/YYYY/MM/`
3. Memory entries are one-per-file
4. `install.sh` is idempotent
5. `.agent/` (instance) and `framework/` (tool) are separate directories

## Reviewing your own change

Before you close the audit task:

- `framework/VERSION` bumped? `CHANGELOG.md` entry?
- `docs/spec.md` matches new behavior?
- Did you test `install.sh` and `upgrade.sh` in a scratch dir?
- Any breaking change has a migration script?
