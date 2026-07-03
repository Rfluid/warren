---
task_id: 2026-07-03-001-document-module-size-convention-after-big-file-refactor
last_updated: 2026-07-03T15:22:17Z
---

# Plan

## Approach
- Just split every >1000-line .rs file in the workspace into module directories
  (app.rs 4163→359, main.rs 1782→97, lib.rs 1098→41, etc). Codify the
  "no giant files" preference so it doesn't regress and future agents don't
  reinvent monoliths.
- Add a code-organization rule to `.agent/context/conventions.md` (checked doc,
  loaded every session).
- Add a `.agent/memory/patterns/` entry capturing the concrete refactor as
  precedent (target size, module-per-concern, tests-out-of-line).
- Add a short pointer in `docs/engineering/architecture.md` so product-facing
  docs reflect it too.

## Success criteria
- Convention doc states a concrete size target + the "tests live in sibling
  files" rule.
- Memory pattern entry backlinks this task and is indexed in
  `.agent/memory/INDEX.md`.
- `docs/engineering/architecture.md` frontmatter `last_verified` refreshed.

## Risks
- None — pure documentation, no code changes.
