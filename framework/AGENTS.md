---
title: Framework agent contract
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs:
  - path: framework/VERSION
  - path: framework/CHANGELOG.md
owner: "@rfluid"
tags: [framework, entrypoint]
---

# framework/AGENTS.md

You are working on the framework itself. Whatever you change ripples to every repo that has installed it. Be deliberate.

## Lifecycle for framework changes

Framework changes ARE tasks — follow the normal lifecycle (`../AGENTS.md` for the contract), plus the extra steps below.

1. **Open an audit task** (`bash framework/scripts/new-task.sh "<title>"`)
2. **Edit** the relevant pieces (`templates/`, `scripts/`, `prompts/`, `docs/`, `install.sh`, `upgrade.sh`)
3. **Test**: run the affected script in a clean target dir, or run `install.sh` against a scratch repo (`mkdir /tmp/scratch && cd /tmp/scratch && git init && /path/to/framework/install.sh .`)
4. **Bump `VERSION`**:
   - **patch** (0.1.0 → 0.1.1): bug, wording, doc-only changes
   - **minor** (0.1.0 → 0.2.0): new feature, backward-compatible
   - **major** (0.1.0 → 1.0.0): breaking — existing installs need migration
5. **Append `CHANGELOG.md`** with a dated entry
6. **Update `docs/spec.md`** if user-visible behavior changed
7. **For breaking changes**: add a migration script under `framework/migrations/<from>-to-<to>.sh` and wire it into `upgrade.sh`

## Where things go

| Adding | Path | Reference from |
|---|---|---|
| Template | `templates/<name>.md` | `docs/spec.md` |
| Script | `scripts/<name>.{sh,py}` | `README.md`, `docs/spec.md` |
| Prompt | `prompts/<name>.md` | `README.md` |
| Convention | `docs/spec.md` | the root `AGENTS.md` if user-facing |
| Migration | `migrations/<from>-to-<to>.sh` | `upgrade.sh` |

## Invariants — do NOT break without a major bump

- Doc frontmatter requires `last_verified` and (when applicable) `source_refs`
- Audit task ids are sortable: `YYYY-MM-DD-NNN-<slug>` inside `tasks/YYYY/MM/`
- Memory entries are one-per-file
- `install.sh` is idempotent: re-running on an existing install leaves user content untouched
- `.agent/` (instance, user data) and `framework/` (tool, source) stay separate

## When in doubt

Read `docs/spec.md`. If behavior is ambiguous, the spec is the contract.
