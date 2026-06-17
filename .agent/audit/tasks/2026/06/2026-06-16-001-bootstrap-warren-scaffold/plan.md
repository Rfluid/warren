---
task_id: 2026-06-16-001-bootstrap-warren-scaffold
last_updated: 2026-06-16T21:45:00Z
---

# Plan

## Approach
- Install the wacraft portable framework into a fresh `warren/` via `install.sh`.
- `git init` (git is the durable DB).
- Lay down a Cargo workspace: `warren-types`, `warren-core`, `warren-cli`,
  `warren-ui` (GPUI). Skeletons only, with module boundaries fixed in code.
- Encode the architecture (sensor/actuator/brain split, approval gate,
  git-as-DB) in `docs/` and `.agent/context/` so a new session can resume.

## Success criteria
- Framework installed; entrypoints + `.agent/` present.
- Cargo workspace + 4 crate skeletons compile-clean in shape (no logic yet).
- docs/ explains vision, architecture, data model, roadmap, open questions.
- .agent/context populated (repos, conventions, glossary, team).

## Risks
- Multi-subscription Claude auth mechanics unverified → flagged as Step 0 spike.
- GPUI not on crates.io → documented as git dep, left unpinned.
