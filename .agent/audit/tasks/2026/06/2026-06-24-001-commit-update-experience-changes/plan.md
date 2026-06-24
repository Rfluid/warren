---
task_id: 2026-06-24-001-commit-update-experience-changes
last_updated: 2026-06-24T17:04:16Z
---

# Plan

## Approach
- Inspect every staged, unstaged, and untracked change before staging.
- Verify formatting and run focused crate tests, including desktop update-check tests.
- Commit the coherent CLI/core/UI update experience in one dependency-complete slice.
- Record the audit separately so product changes remain reviewable on their own.

## Success criteria
- All update-related source and lockfile changes are committed with a descriptive Conventional Commit message.
- The update parser and affected crates pass their focused tests, and rustfmt is clean.
- The repository audit records the scope, validation, and resulting commit hashes.

## Risks
- The update command executes downloaded installer scripts outside a source checkout; this is intentional but operationally sensitive.
- Desktop-only dependencies can fail in a constrained build environment; preserve the no-default-features fallback.
