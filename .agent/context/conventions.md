---
title: Conventions
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: Cargo.toml
  - path: docs/user-flows.md
owner: "@rfluid"
tags: [context, conventions]
---

# Conventions

## Language & layout

- **Rust**, edition 2021, single Cargo workspace. Shared deps pinned in
  `[workspace.dependencies]` and inherited via `dep.workspace = true`.
- Crate naming: `warren-*`. Binaries: `warren` (cli), `warren-ui`.
- `rustfmt` defaults; `clippy` clean before commit.

## Architecture invariants (do not violate)

1. **Sensors never act.** Observation code holds no actuator capability.
2. **No actuator fires without passing the approval queue.** Trust is
   two-class: outward comms always `RequireHuman` (draft → human edit →
   approve → send on wire; never silent); internal work `Auto` by default,
   toggled per task. See `docs/user-flows.md`.
3. **SQLite is the durable store, git-synced as text.** Durable tables are
   serialized to diffable files and committed; the `.db` rebuilds on pull. Only
   the memory recall index is ephemeral. (Replaces the old git-durable /
   SQLite-ephemeral split.)
4. **Secrets never enter git.** Reference credentials by `CredentialRef.name`.
5. **Workspace is the isolation boundary.** Per-workspace config, sensors,
   policy, credential/subscription, git remotes.

## Commit messages

Conventional Commits: `feat`/`fix`/`chore`/`docs`/`refactor`/`perf`/`test`,
optional scope, imperative tone. Example: `feat(core): add workspace registry`.

## Docs discipline

Every doc (in `docs/` and `.agent/`) carries YAML frontmatter with
`last_verified` + `source_refs`. When you touch code a doc references, refresh
those fields. Run `framework/scripts/doc-staleness.py` to find drift.

## Task lifecycle

Non-trivial work follows the framework lifecycle: open a task with
`framework/scripts/new-task.sh`, write `plan.md`, log `steps.md`, close with
`outcome.md`. See root `AGENTS.md`.
